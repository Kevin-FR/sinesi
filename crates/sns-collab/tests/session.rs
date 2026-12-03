use sns_collab::*;
use sns_model::{Decimal, DeviceKind, Id, LanConfig, Position, Project, VirtualFile};
use sns_topology::Editor;
use std::collections::{BTreeMap, BTreeSet};

fn id(value: &str) -> Id {
    Id::new(value).unwrap()
}

fn fixture() -> Project {
    serde_json::from_str(include_str!("../../../fixtures/valid/lan.json")).unwrap()
}

fn host() -> Host {
    Host::new(Editor::new(fixture()).unwrap(), "Table A".into()).unwrap()
}

fn join_as(host: &mut Host, version: u32, name: &str) -> Result<Id, Rejected> {
    let profile = host.editor().project();
    host.join(
        version,
        Join {
            project_schema_version: profile.schema_version,
            semantic_profile: profile.semantic_profile.clone(),
            pseudonym: name.to_owned(),
        },
    )
}

fn request(command_id: &str, base_revision: u64, intent: Intent) -> Request {
    Request {
        command_id: id(command_id),
        base_revision: Decimal(base_revision),
        intent,
    }
}

fn config(host: &Host, target: &str, label: &str) -> Intent {
    let project = host.editor().project();
    let mut device = Box::new(project.device(&id(target)).unwrap().clone());
    device.label = label.to_owned();
    Intent::Configure {
        device,
        lan: project
            .lan
            .get(&id(target))
            .cloned()
            .unwrap_or_else(LanConfig::default),
    }
}

fn lease(
    host: &mut Host,
    author: &Id,
    target: &str,
    action: LeaseAction,
    now: u64,
) -> Result<LeaseState, Rejected> {
    host.lease(
        author,
        LeaseRequest {
            device: id(target),
            action,
        },
        now,
    )
}

fn verified(decision: Decision) -> std::sync::Arc<Accepted> {
    match decision {
        Decision::Accepted(accepted) => accepted,
        Decision::Rejected(rejected) => panic!("expected acceptance, got {rejected:?}"),
    }
}
fn denied(decision: Decision) -> std::sync::Arc<Rejected> {
    match decision {
        Decision::Rejected(rejected) => rejected,
        Decision::Accepted(_) => panic!("expected rejection"),
    }
}

#[test]
fn classroom_admits_read_only_followers_and_orders_only_host_projections() {
    let mut host = host();
    let teacher = host.owner().clone();
    let profile = host.editor().project();
    let join = Join {
        project_schema_version: profile.schema_version,
        semantic_profile: profile.semantic_profile.clone(),
        pseudonym: "Observer".into(),
    };
    let observer = host.follow(VERSION, join.clone()).unwrap();
    let positions = vec![Position {
        device_id: id("host-a"),
        x: 95.,
        y: 65.,
    }];
    assert_eq!(
        denied(
            host.submit(
                &observer,
                request("observe", 0, Intent::Move { positions }),
                0
            )
            .0
        )
        .code,
        "collab.observer_read_only"
    );
    assert_eq!(
        lease(&mut host, &observer, "host-a", LeaseAction::Acquire, 0)
            .unwrap_err()
            .code,
        "collab.observer_read_only"
    );

    let mut projection = Projection {
        revision: Decimal(0),
        generation: Decimal(1),
        sequence: Decimal(1),
        simulation: Some(SimulationObservation {
            time_us: Decimal(90),
            running: true,
            events: vec![],
        }),
    };
    assert!(host.publish(&observer, projection.clone()).is_err());
    assert!(host.projection().is_none());
    host.publish(&teacher, projection.clone()).unwrap();
    assert!(host.publish(&teacher, projection.clone()).is_err());
    projection.sequence = Decimal(2);
    projection.simulation.as_mut().unwrap().time_us = Decimal(89);
    assert!(host.publish(&teacher, projection.clone()).is_err());
    projection.simulation = None;
    host.publish(&teacher, projection.clone()).unwrap();
    projection.sequence = Decimal(3);
    projection.simulation = Some(SimulationObservation {
        time_us: Decimal(0),
        running: false,
        events: vec![],
    });
    assert!(host.publish(&teacher, projection.clone()).is_err());
    projection.generation = Decimal(2);
    projection.revision = Decimal(1);
    assert!(host.publish(&teacher, projection.clone()).is_err());
    projection.revision = Decimal(0);
    host.publish(&teacher, projection.clone()).unwrap();
    assert_eq!(host.projection(), Some(&projection));

    for _ in 0..MAX_CLASSROOM_PARTICIPANTS - 2 {
        host.follow(VERSION, join.clone()).unwrap();
    }
    assert_eq!(
        host.follow(VERSION, join).unwrap_err().code,
        "collab.session_full"
    );
}

#[test]
fn voluntary_report_is_bounded_idempotent_and_excluded_from_project_bytes() {
    let mut host = host();
    let student = join_as(&mut host, VERSION, "Class participant").unwrap();
    let before = host.snapshot().unwrap();
    let mut report = MissionSubmission {
        id: id("report-1"),
        mission: "some-mission".into(),
        hints_used: 1,
        stars: Some(2),
        objectives: BTreeMap::from([("one-objective".into(), true)]),
    };
    assert!(host.submit_report(&student, &report).unwrap());
    assert!(!host.submit_report(&student, &report).unwrap());
    report.stars = Some(3);
    assert_eq!(
        host.submit_report(&student, &report),
        Err("collab.invalid_message")
    );
    report.hints_used = 0;
    assert_eq!(
        host.submit_report(&student, &report),
        Err("collab.command_id_reused")
    );
    for n in 1..MAX_CLASSROOM_REPORTS {
        report.id = id(&format!("next-{n}"));
        host.submit_report(&student, &report).unwrap();
    }
    report.id = id("too-many");
    assert_eq!(
        host.submit_report(&student, &report),
        Err("collab.report_limit")
    );
    let after = host.snapshot().unwrap();
    assert_eq!(before.project_sha256, after.project_sha256);
    assert_eq!(
        serde_json::to_vec(&before.project).unwrap(),
        serde_json::to_vec(&after.project).unwrap()
    );
}

#[test]
fn selective_undo_replays_a_proven_inverse_and_refuses_an_intersection() {
    let mut host = host();
    let teacher = host.owner().clone();
    let student = join_as(&mut host, VERSION, "Learner").unwrap();
    let original = host.editor().project().layout.devices[0].clone();
    let mut replica = Replica::new(&host.snapshot().unwrap()).unwrap();
    let position = |device: &str, x| Position {
        device_id: id(device),
        x,
        y: 50.,
    };
    let movement = |device: &str, x| Intent::Move {
        positions: vec![position(device, x)],
    };
    let first = verified(
        host.submit(&teacher, request("move-a", 0, movement("host-a", 20.)), 0)
            .0,
    );
    replica.apply(&first).unwrap();
    let second = verified(
        host.submit(&student, request("move-b", 1, movement("host-b", 40.)), 0)
            .0,
    );
    replica.apply(&second).unwrap();
    let undo = Intent::UndoSelection {
        revision: Decimal(1),
    };
    let rejected = denied(
        host.submit(&student, request("foreign-undo", 2, undo.clone()), 0)
            .0,
    );
    assert_eq!(rejected.code, "collab.history_owned");
    assert_eq!(rejected.author, Some(teacher.clone()));
    let accepted = verified(
        host.submit(&teacher, request("undo-a", 2, undo.clone()), 0)
            .0,
    );
    assert!(replica.apply(&accepted).is_err());
    replica.synchronize(&host.snapshot().unwrap()).unwrap();
    replica.apply(&accepted).unwrap();
    let layout = &replica.editor().project().layout.devices;
    assert_eq!(
        layout.iter().find(|p| p.device_id == id("host-a")).unwrap(),
        &original
    );
    assert_eq!(
        layout
            .iter()
            .find(|p| p.device_id == id("host-b"))
            .unwrap()
            .x,
        40.
    );
    let rejected = denied(host.submit(&teacher, request("undo-a-again", 3, undo), 0).0);
    assert_eq!(rejected.code, "collab.conflict");
    assert_eq!(rejected.entities, BTreeSet::from([id("host-a")]));
    assert_eq!(rejected.conflicting_revision, Some(Decimal(3)));

    verified(
        host.submit(
            &teacher,
            request(
                "move-both",
                3,
                Intent::Move {
                    positions: vec![position("host-a", 60.), position("host-b", 65.)],
                },
            ),
            0,
        )
        .0,
    );
    verified(
        host.submit(&student, request("overlap", 4, movement("host-b", 70.)), 0)
            .0,
    );
    let before = host.snapshot().unwrap();
    let rejected = denied(
        host.submit(
            &teacher,
            request(
                "conflicting-undo",
                5,
                Intent::UndoSelection {
                    revision: Decimal(4),
                },
            ),
            0,
        )
        .0,
    );
    assert_eq!(rejected.code, "collab.conflict");
    assert_eq!(rejected.entities, BTreeSet::from([id("host-b")]));
    assert_eq!(rejected.author, Some(student));
    assert_eq!(rejected.conflicting_revision, Some(Decimal(5)));
    let after = host.snapshot().unwrap();
    assert_eq!(after.revision, before.revision);
    assert_eq!(after.project_sha256, before.project_sha256);
}

#[test]
fn classroom_envelopes_match_schema_and_reserve_new_messages_for_protocol_two() {
    let schema = jsonschema::validator_for(
        &serde_json::from_str(include_str!(
            "../../../contracts/collab-message.schema.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let messages = [
        Message::Projection(Projection {
            revision: Decimal(0),
            generation: Decimal(1),
            sequence: Decimal(1),
            simulation: None,
        }),
        Message::Report(MissionSubmission {
            id: id("report-1"),
            mission: "lesson".into(),
            hints_used: 0,
            stars: Some(3),
            objectives: BTreeMap::from([("goal".into(), true)]),
        }),
        Message::ReportReceipt(SubmissionReceipt {
            id: id("report-1"),
            error: None,
        }),
        Message::Intent(request(
            "undo",
            2,
            Intent::UndoSelection {
                revision: Decimal(1),
            },
        )),
    ];
    for message in messages {
        let bytes = Envelope::new(message).encode(MAX_FRAME_BYTES).unwrap();
        let mut value = serde_json::from_slice(&bytes).unwrap();
        schema.validate(&value).unwrap();
        assert_eq!(
            Envelope::decode(&bytes, MAX_FRAME_BYTES)
                .unwrap()
                .encode(MAX_FRAME_BYTES)
                .unwrap(),
            bytes
        );
        value["protocol_version"] = serde_json::json!(1);
        assert!(!schema.is_valid(&value));
    }
}

#[test]
fn fixture_cases_conform_to_the_wire_and_do_not_change_revision_on_rejection() {
    let specification: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/valid/collaboration-intentions.json"
    ))
    .unwrap();
    let schema = jsonschema::validator_for(
        &serde_json::from_str(include_str!(
            "../../../contracts/collab-message.schema.json"
        ))
        .unwrap(),
    )
    .unwrap();
    for case in specification["cases"].as_array().unwrap() {
        let mut host = host();
        let first = host.owner().clone();
        let mut statuses = Vec::new();
        let mut check_wire = |message| {
            let envelope = Envelope::new(message);
            let bytes = envelope.encode(MAX_SNAPSHOT_BYTES).unwrap();
            let value = serde_json::from_slice(&bytes).unwrap();
            schema.validate(&value).unwrap();
            let decoded = Envelope::decode(&bytes, MAX_SNAPSHOT_BYTES).unwrap();
            assert_eq!(decoded.encode(MAX_SNAPSHOT_BYTES).unwrap(), bytes);
            statuses.push(());
        };
        check_wire(Message::Snapshot(Box::new(host.snapshot().unwrap())));
        let version = case["join_protocol_version"]
            .as_u64()
            .or_else(|| specification["protocol_version"].as_u64())
            .unwrap() as u32;
        match join_as(&mut host, version, "Table B") {
            Ok(second) => {
                let target = case["first"]["target"].as_str().unwrap();
                let original = request("c1", 0, config(&host, target, "Configuration A"));
                check_wire(Message::Intent(original.clone()));
                let first_lease =
                    lease(&mut host, &first, target, LeaseAction::Acquire, 0).unwrap();
                check_wire(Message::LeaseState(first_lease));
                let accepted = verified(host.submit(&first, original.clone(), 0).0);
                check_wire(Message::Accepted(Box::new((*accepted).clone())));
                if let Some(target) = case["second"]["target"].as_str() {
                    let other = request("c2", 0, config(&host, target, "Configuration B"));
                    lease(&mut host, &first, "host-a", LeaseAction::Release, 1).unwrap();
                    lease(&mut host, &second, target, LeaseAction::Acquire, 1).unwrap();
                    let (decision, fresh) = host.submit(&second, other, 1);
                    assert!(!fresh);
                    if case["decisions"][1] == "accepted" {
                        assert_eq!(verified(decision).revision.0, 2);
                    } else {
                        let rejected = denied(decision);
                        assert_eq!(rejected.code, case["decisions"][1]);
                        assert!(rejected.entities.contains(&id(target)));
                        assert_eq!(rejected.author.as_ref(), Some(&first));
                        assert_eq!(rejected.conflicting_revision, Some(Decimal(1)));
                        check_wire(Message::Rejected((*rejected).clone()));
                    }
                } else {
                    let (decision, repeated) = host.submit(&first, original.clone(), 2);
                    assert!(repeated);
                    assert!(std::sync::Arc::ptr_eq(&accepted, &verified(decision)));
                    let altered = Request {
                        base_revision: Decimal(1),
                        ..original
                    };
                    assert_eq!(
                        denied(host.submit(&first, altered, 2).0).code,
                        "collab.command_id_reused"
                    );
                }
            }
            Err(rejected) => {
                assert_eq!(rejected.code, case["decisions"][0]);
                check_wire(Message::Rejected(rejected));
            }
        }
        assert_eq!(host.editor().revision().to_string(), case["final_revision"]);
        assert!(!statuses.is_empty());
    }
    let incompatible = br#"{"protocol_version":1,"type":"join","payload":{}}"#;
    assert_eq!(
        Envelope::decode(incompatible, MAX_FRAME_BYTES)
            .unwrap_err()
            .code,
        "collab.incompatible_version"
    );
}

#[test]
fn three_replicas_match_after_seeded_intentions_and_duplicate_delivery() {
    let mut host = host();
    let authors = [
        host.owner().clone(),
        join_as(&mut host, VERSION, "Table B").unwrap(),
        join_as(&mut host, VERSION, "Table C").unwrap(),
    ];
    let mut replicas =
        std::array::from_fn::<_, 3, _>(|_| Replica::new(&host.snapshot().unwrap()).unwrap());
    let mut seed = 7325_u32;
    let mut accepted_count = 0;
    let mut rejected_count = 0;
    for number in 0..120_u32 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let actor = &authors[(seed % 3) as usize];
        let revision = host.editor().revision();
        let base = if seed.is_multiple_of(13) {
            revision + 1
        } else {
            revision.saturating_sub(u64::from(seed % 3))
        };
        let intent = match seed % 7 {
            0 => Intent::AddDevice {
                kind: DeviceKind::Workstation,
                label: None,
                x: number as f32,
                y: 50.,
            },
            1 => Intent::Duplicate {
                selection: BTreeSet::from([id("host-a")]),
                dx: 15.,
                dy: 30.,
            },
            _ => Intent::Move {
                positions: vec![Position {
                    device_id: id("host-a"),
                    x: number as f32,
                    y: 75.,
                }],
            },
        };
        let request = request(&format!("step-{number}"), base, intent);
        let (decision, duplicate) = host.submit(actor, request.clone(), u64::from(number) * 7);
        assert!(!duplicate);
        match decision {
            Decision::Accepted(accepted) => {
                accepted_count += 1;
                for replica in &mut replicas {
                    replica.apply(&accepted).unwrap();
                    replica.apply(&accepted).unwrap();
                    assert_eq!(replica.editor().project(), host.editor().project());
                    assert_eq!(
                        replica.editor().identity_serial(),
                        host.editor().identity_serial()
                    );
                }
            }
            Decision::Rejected(rejected) => {
                rejected_count += 1;
                if base > revision {
                    assert_eq!(rejected.code, "collab.incompatible_revision");
                } else {
                    assert_eq!(rejected.code, "collab.conflict", "{rejected:?}");
                    assert!(rejected.entities.contains(&id("host-a")), "{rejected:?}");
                    assert!(
                        rejected.author.is_some() && rejected.conflicting_revision.is_some(),
                        "{rejected:?}"
                    );
                }
                assert_eq!(rejected.revision.0, revision);
            }
        }
        assert!(host.submit(actor, request, u64::from(number) * 7 + 1).1);
    }
    assert!(accepted_count > 80);
    assert!(rejected_count > 0);
}

#[test]
fn lease_expiration_runtime_return_history_and_late_join_restore_authoritative_state() {
    let mut host = host();
    let first = host.owner().clone();
    let second = join_as(&mut host, VERSION, "Table B").unwrap();
    lease(&mut host, &first, "host-a", LeaseAction::Acquire, 1).unwrap();
    let locked = lease(&mut host, &second, "host-a", LeaseAction::Acquire, LEASE_MS).unwrap_err();
    assert_eq!(locked.author.as_ref(), Some(&first));
    assert_eq!(host.expire(LEASE_MS + 1)[0].owner, None);
    lease(
        &mut host,
        &second,
        "host-a",
        LeaseAction::Acquire,
        LEASE_MS + 1,
    )
    .unwrap();
    let project = host.editor().project();
    let a = project.device(&id("host-a")).unwrap();
    let mut files = a.files.clone();
    files.push(VirtualFile {
        path: "/cours.txt".into(),
        media_type: "text/plain".into(),
        data_base64: "b2s=".into(),
    });
    let runtime = Intent::Runtime {
        devices: vec![RuntimeDevice {
            device: a.id.clone(),
            applications: a.applications.clone(),
            files,
            gateway: a.network.gateway.clone(),
            firewall: a.network.firewall.clone(),
            presentation: None,
        }],
        project_schema_version: project.schema_version,
        semantic_profile: project.semantic_profile.clone(),
    };
    let mut replica = Replica::new(&host.snapshot().unwrap()).unwrap();
    let accepted = verified(
        host.submit(&second, request("importer", 0, runtime), LEASE_MS + 2)
            .0,
    );
    replica.apply(&accepted).unwrap();
    assert!(
        replica
            .editor()
            .project()
            .device(&id("host-a"))
            .unwrap()
            .files
            .iter()
            .any(|f| f.path == "/cours.txt")
    );
    assert_eq!(
        host.lease_states(LEASE_MS + 3)[0].expires_at_ms,
        Some(Decimal(LEASE_MS * 2 + 2))
    );
    let blocked = denied(
        host.submit(&first, request("annuler", 1, Intent::Undo), LEASE_MS + 3)
            .0,
    );
    assert_eq!(blocked.code, "collab.history_owned");
    let mut late = Replica::new(&host.snapshot().unwrap()).unwrap();
    let undo = verified(
        host.submit(&second, request("annuler", 1, Intent::Undo), LEASE_MS + 4)
            .0,
    );
    assert_eq!(late.apply(&undo).unwrap_err().code, "collab.desync");
    late.synchronize(&host.snapshot().unwrap()).unwrap();
    assert!(
        late.editor()
            .project()
            .device(&id("host-a"))
            .unwrap()
            .files
            .iter()
            .all(|f| f.path != "/cours.txt")
    );
    let redo = verified(
        host.submit(&second, request("retablir", 2, Intent::Redo), LEASE_MS + 5)
            .0,
    );
    assert_eq!(redo.revision, Decimal(3));
    assert_eq!(host.leave(&second)[0].owner, None);
    assert!(host.lease_states(LEASE_MS + 6).is_empty());
    replica.synchronize(&host.snapshot().unwrap()).unwrap();
    assert_eq!(replica.editor().project(), host.editor().project());
}

#[test]
fn a_divergent_receipt_preserves_the_last_good_copy_and_requests_a_snapshot() {
    let mut host = host();
    let actor = host.owner().clone();
    let initial = host.snapshot().unwrap();
    let mut replica = Replica::new(&initial).unwrap();
    let next = request(
        "nouveau",
        0,
        Intent::AddDevice {
            kind: DeviceKind::Notebook,
            label: None,
            x: 480.,
            y: 20.,
        },
    );
    let mut tampered = (*verified(host.submit(&actor, next, 0).0)).clone();
    tampered.project_sha256 = "0".repeat(64);
    assert_eq!(replica.apply(&tampered).unwrap_err().code, "collab.desync");
    assert_eq!(replica.editor().revision(), 0);
    assert_eq!(replica.editor().project(), &initial.project);
    replica.synchronize(&host.snapshot().unwrap()).unwrap();
    assert_eq!(replica.editor().project(), host.editor().project());
}
