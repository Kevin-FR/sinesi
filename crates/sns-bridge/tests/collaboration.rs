#![cfg(not(target_arch = "wasm32"))]
use base64::{Engine, engine::general_purpose::STANDARD};
use sns_bridge::collaboration::{Action, Code, JoinSession, Profile, Session, SessionEvent};
use sns_collab::{
    Host, Intent, MissionSubmission, Projection, Replica, Request, SimulationObservation,
    project_digest,
};
use sns_model::{
    Decimal, DeviceKind, Id, MAX_BODY_BYTES, MAX_PROJECT_DOCUMENT_BYTES, Position, Project,
    VirtualFile,
};
use sns_topology::Editor;
use std::{
    collections::BTreeMap,
    net::SocketAddr,
    time::{Duration, Instant},
};

#[track_caller]
fn waiting<T>(session: &mut Session, mut predicate: impl FnMut(SessionEvent) -> Option<T>) -> T {
    let until = Instant::now() + Duration::from_secs(12);
    loop {
        for event in session.poll() {
            if let Some(value) = predicate(event) {
                return value;
            }
        }
        assert!(Instant::now() < until, "expected collaboration event");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn start(editor: Editor) -> (Session, SocketAddr, Code) {
    start_with(editor, Session::host)
}

fn start_with(
    editor: Editor,
    listener: impl FnOnce(SocketAddr, Host) -> Result<Session, sns_model::Diagnostic>,
) -> (Session, SocketAddr, Code) {
    let mut host = listener(
        "127.0.0.1:0".parse().unwrap(),
        Host::new(editor, "Table A".into()).unwrap(),
    )
    .unwrap();
    let (endpoint, code) = waiting(&mut host, |event| match event {
        SessionEvent::Listening { endpoint, code } => Some((endpoint, code)),
        SessionEvent::Closed(reason) => panic!("{reason}"),
        _ => None,
    });
    (host, endpoint, code)
}

#[test]
fn protected_classroom_converges_for_observers_and_delivers_the_report_only_to_host() {
    let (mut host, endpoint, code) = start_with(Editor::empty(), Session::host_classroom);
    assert!(code.is_protected());
    let options = |name: &str, code: Code| JoinSession {
        endpoint,
        code,
        pseudonym: name.into(),
        expected_profile: None,
    };
    let mut observer =
        Session::follow(options("Follower", Code::parse(code.as_str()).unwrap())).unwrap();
    assert_eq!(replica(&mut observer).editor().revision(), 0);
    let mut editor = Session::join(options("Class member", code.clone())).unwrap();
    replica(&mut editor);

    observer
        .send(Action::Submit(add("observer-edit", 0)))
        .unwrap();
    let refusal = waiting(&mut observer, |event| match event {
        SessionEvent::Rejected(rejected) => Some(rejected),
        SessionEvent::Closed(reason) => panic!("{reason}"),
        _ => None,
    });
    assert_eq!(refusal.code, "collab.observer_read_only");

    let projection = Projection {
        generation: Decimal(1),
        revision: Decimal(0),
        sequence: Decimal(1),
        simulation: Some(SimulationObservation {
            time_us: Decimal(120),
            running: false,
            events: vec![],
        }),
    };
    assert_eq!(
        observer
            .send(Action::Publish(projection.clone()))
            .unwrap_err()
            .code,
        "collab.projection_refused"
    );
    host.send(Action::Publish(projection.clone())).unwrap();
    let projected = |event| match event {
        SessionEvent::Projection(projection) => Some(projection),
        SessionEvent::Closed(reason) => panic!("{reason}"),
        _ => None,
    };
    assert_eq!(waiting(&mut observer, projected), projection);
    assert_eq!(waiting(&mut editor, projected), projection);
    editor
        .send(Action::Submit(add("while-running", 0)))
        .unwrap();
    let locked = waiting(&mut editor, |event| match event {
        SessionEvent::Rejected(rejected) => Some(rejected.code.clone()),
        _ => None,
    });
    assert_eq!(locked, "collab.simulation_locked");
    let mut late = Session::follow(options("Late follower", code)).unwrap();
    let mut installed_snapshot = false;
    assert_eq!(
        waiting(&mut late, |event| {
            if let SessionEvent::Snapshot(snapshot) = event {
                assert_eq!(snapshot.revision, Decimal(0));
                installed_snapshot = true;
                None
            } else {
                projected(event).inspect(|_| assert!(installed_snapshot))
            }
        }),
        projection
    );

    let report = MissionSubmission {
        id: Id::new("report-1").unwrap(),
        mission: "local-mission".into(),
        hints_used: 0,
        stars: Some(3),
        objectives: BTreeMap::from([("ping".into(), true)]),
    };
    assert!(
        host.poll()
            .into_iter()
            .all(|event| !matches!(event, SessionEvent::ReportReceived { .. }))
    );
    observer.send(Action::HandIn(report.clone())).unwrap();
    let (name, received) = waiting(&mut host, |event| match event {
        SessionEvent::ReportReceived { pseudonym, report } => Some((pseudonym, report)),
        _ => None,
    });
    assert_eq!(name, "Follower");
    assert_eq!(received, report);
    let receipt = waiting(&mut observer, |event| match event {
        SessionEvent::ReportReceipt(receipt) => Some(receipt),
        _ => None,
    });
    assert_eq!(receipt.id, report.id);
    assert!(receipt.error.is_none());
    assert!(editor.poll().into_iter().all(|event| !matches!(
        event,
        SessionEvent::ReportReceipt(_) | SessionEvent::ReportReceived { .. }
    )));
}

#[test]
fn protected_classroom_reports_the_partial_conflict_and_replicates_a_disjoint_undo() {
    let project: Project =
        serde_json::from_str(include_str!("../../../fixtures/valid/lan.json")).unwrap();
    let [a, b, c] = ["host-a", "host-b", "host-c"].map(|name| Id::new(name).unwrap());
    let original_c = project
        .layout
        .devices
        .iter()
        .find(|p| p.device_id == c)
        .unwrap()
        .clone();
    let (host, endpoint, code) = start_with(Editor::new(project).unwrap(), Session::host_classroom);
    let mut guest = join(endpoint, code.clone(), None);
    let mut guest_copy = replica(&mut guest);
    let submit = |session: &Session, name: &str, base, intent| {
        session
            .send(Action::Submit(Request {
                command_id: Id::new(name).unwrap(),
                base_revision: Decimal(base),
                intent,
            }))
            .unwrap();
    };
    let movement = |positions: &[(&Id, f32)]| Intent::Move {
        positions: positions
            .iter()
            .map(|(id, x)| Position {
                device_id: (*id).clone(),
                x: *x,
                y: 80.,
            })
            .collect(),
    };
    let undo = |revision| Intent::UndoSelection {
        revision: Decimal(revision),
    };
    let move_accepted = |event| match event {
        SessionEvent::Accepted(accepted) => Some(accepted),
        SessionEvent::Rejected(rejected) => panic!("{rejected:?}"),
        SessionEvent::Closed(reason) => panic!("{reason}"),
        _ => None,
    };
    for (name, base, intent) in [
        ("move-c", 0, movement(&[(&c, 310.)])),
        ("move-pair", 1, movement(&[(&a, 130.), (&b, 430.)])),
    ] {
        submit(&guest, name, base, intent);
        let accepted = waiting(&mut guest, move_accepted);
        assert_eq!(accepted.revision, Decimal(base + 1));
        guest_copy.apply(&accepted).unwrap();
    }
    submit(&host, "move-b", 2, movement(&[(&b, 450.)]));
    let conflicting_move = waiting(&mut guest, move_accepted);
    assert_eq!(conflicting_move.revision, Decimal(3));
    guest_copy.apply(&conflicting_move).unwrap();

    let mut observer = Session::follow(JoinSession {
        endpoint,
        code,
        pseudonym: "Follower".into(),
        expected_profile: None,
    })
    .unwrap();
    let mut observer_copy = replica(&mut observer);
    assert_eq!(observer_copy.editor().revision(), 3);
    submit(&guest, "undo-pair", 3, undo(2));
    let rejection = waiting(&mut guest, |event| match event {
        SessionEvent::Rejected(rejected) => Some(rejected),
        SessionEvent::Closed(reason) => panic!("{reason}"),
        _ => None,
    });
    assert_eq!(rejection.code, "collab.conflict");
    assert_eq!(rejection.revision, Decimal(3));
    assert_eq!(rejection.author.as_ref(), Some(&conflicting_move.author));
    assert_eq!(rejection.conflicting_revision, Some(Decimal(3)));
    assert_eq!(rejection.entities, [b.clone()].into());

    submit(&guest, "undo-c", 3, undo(1));
    for (session, copy) in [
        (&mut guest, &mut guest_copy),
        (&mut observer, &mut observer_copy),
    ] {
        waiting(session, |event| match event {
            SessionEvent::Snapshot(snapshot) => {
                assert_eq!(snapshot.revision, Decimal(4));
                copy.synchronize(&snapshot).unwrap();
                None
            }
            SessionEvent::Accepted(accepted) => {
                assert_eq!(accepted.request.command_id.as_str(), "undo-c");
                assert_eq!(copy.editor().revision(), 4, "snapshot must precede receipt");
                copy.apply(&accepted).unwrap();
                Some(())
            }
            SessionEvent::Closed(reason) => panic!("{reason}"),
            _ => None,
        });
        let layout = &copy.editor().project().layout.devices;
        assert_eq!(layout.iter().find(|p| p.device_id == a).unwrap().x, 130.);
        assert_eq!(layout.iter().find(|p| p.device_id == b).unwrap().x, 450.);
        assert_eq!(layout.iter().find(|p| p.device_id == c), Some(&original_c));
    }
    assert_eq!(
        guest_copy.editor().project(),
        observer_copy.editor().project()
    );
}

#[test]
fn wrong_classroom_key_is_refused_without_plaintext_fallback() {
    let (_host, endpoint, code) = start_with(Editor::empty(), Session::host_classroom);
    let invitation = code.as_str();
    let replacement = if invitation.as_bytes()[5] == b'A' {
        "B"
    } else {
        "A"
    };
    let wrong = Code::parse(&format!(
        "{}{replacement}{}",
        &invitation[..5],
        &invitation[6..]
    ))
    .unwrap();
    let mut wrong_peer = join(endpoint, wrong, None);
    assert_eq!(closed(&mut wrong_peer), "collab.auth_failed");
    // The legacy team code cannot follow or establish a protected session.
    let legacy = Code::parse("ABCDEFGH").unwrap();
    let mut legacy_peer = join(endpoint, legacy.clone(), None);
    assert_eq!(closed(&mut legacy_peer), "collab.protection_required");
    let denied = Session::follow(JoinSession {
        endpoint,
        code: legacy,
        pseudonym: "Follower".into(),
        expected_profile: None,
    });
    let Err(error) = denied else {
        panic!("a legacy invitation followed a class")
    };
    assert_eq!(error.code, "collab.protection_required");
    let mut admitted = join(endpoint, code, None);
    replica(&mut admitted);
}

fn join(endpoint: SocketAddr, code: Code, expected_profile: Option<Profile>) -> Session {
    Session::join(JoinSession {
        endpoint,
        code,
        pseudonym: "Table B".into(),
        expected_profile,
    })
    .unwrap()
}

fn replica(peer: &mut Session) -> Replica {
    waiting(peer, |event| match event {
        SessionEvent::Snapshot(snapshot) => Some(Replica::new(&snapshot).unwrap()),
        SessionEvent::Closed(reason) => panic!("{reason}"),
        _ => None,
    })
}

fn closed(peer: &mut Session) -> &'static str {
    waiting(peer, |event| match event {
        SessionEvent::Closed(reason) => Some(reason),
        _ => None,
    })
}

fn add(command_id: &str, base: u64) -> Request {
    Request {
        command_id: Id::new(command_id).unwrap(),
        base_revision: Decimal(base),
        intent: Intent::AddDevice {
            kind: DeviceKind::Workstation,
            label: None,
            x: 80.,
            y: 100.,
        },
    }
}

#[test]
fn two_local_participants_receive_the_same_receipt_and_retain_the_copy_after_host_loss() {
    let (mut host, endpoint, code) = start(Editor::empty());
    let mut peer = join(endpoint, code.clone(), None);
    let mut copy = replica(&mut peer);
    let request = add("creation", 0);
    peer.send(Action::Submit(request.clone())).unwrap();
    let accepted = waiting(&mut host, |event| match event {
        SessionEvent::Accepted(accepted) => Some(accepted),
        SessionEvent::Closed(reason) => panic!("{reason}"),
        _ => None,
    });
    assert_eq!(accepted.revision, Decimal(1));
    let peer_receipt = |event| match event {
        SessionEvent::Accepted(accepted) => Some(accepted),
        SessionEvent::Closed(reason) => panic!("{reason}"),
        _ => None,
    };
    let response = waiting(&mut peer, peer_receipt);
    copy.apply(&response).unwrap();
    peer.send(Action::Submit(request)).unwrap();
    let repeat = waiting(&mut peer, peer_receipt);
    copy.apply(&repeat).unwrap();
    assert_eq!(repeat.project_sha256, accepted.project_sha256);

    drop(host);
    assert!(matches!(
        closed(&mut peer),
        "collab.closed" | "collab.host_lost"
    ));
    assert_eq!(copy.editor().revision(), 1);
    assert_eq!(copy.editor().project().devices.len(), 1);
    assert_eq!(
        project_digest(copy.editor().project()).unwrap(),
        accepted.project_sha256
    );
}

#[test]
fn incompatible_profile_and_public_target_are_refused() {
    let (_host, endpoint, code) = start(Editor::empty());
    let mut peer = join(
        endpoint,
        code.clone(),
        Some(Profile {
            schema_version: 8,
            semantic_profile: "unavailable".into(),
        }),
    );
    assert_eq!(closed(&mut peer), "collab.incompatible_version");
    let result = Session::join(JoinSession {
        endpoint: "203.0.113.12:9456".parse().unwrap(),
        code,
        pseudonym: "Table B".into(),
        expected_profile: None,
    });
    let Err(error) = result else {
        panic!("address should be refused during activation")
    };
    assert_eq!(error.code, "collab.address_not_private");
}

#[test]
fn repeated_wrong_code_is_refused_then_the_local_address_is_temporarily_locked() {
    let (_host, endpoint, code) = start(Editor::empty());
    let mut different = if code.as_str() == "BBBBBBBB" {
        "CCCCCCCC"
    } else {
        "BBBBBBBB"
    };
    for _ in 0..3 {
        let mut peer = join(endpoint, Code::parse(different).unwrap(), None);
        assert_eq!(closed(&mut peer), "collab.auth_failed");
        different = if different == "BBBBBBBB" && code.as_str() != "CCCCCCCC" {
            "CCCCCCCC"
        } else {
            "BBBBBBBB"
        };
        std::thread::sleep(Duration::from_millis(60));
    }
    let mut peer = join(endpoint, code, None);
    assert_eq!(closed(&mut peer), "collab.auth_locked");
}

#[test]
fn a_project_near_eight_mib_is_fragmented_and_checked_before_admission_to_the_replica() {
    let mut editor = Editor::empty();
    editor
        .apply(
            0,
            sns_topology::Edit::Add {
                kind: DeviceKind::Workstation,
                x: 75.,
                y: 72.,
            },
        )
        .unwrap();
    let mut project = editor.project().clone();
    let megabyte = STANDARD.encode(vec![61_u8; MAX_BODY_BYTES]);
    for n in 0..6 {
        project.devices[0].files.push(VirtualFile {
            path: format!("/cours-{n}.bin"),
            media_type: "application/octet-stream".into(),
            data_base64: if n == 5 {
                megabyte[..megabyte.len() - 4096].to_owned()
            } else {
                megabyte.clone()
            },
        });
    }
    let length = serde_json::to_vec(&project).unwrap().len();
    assert!(length <= MAX_PROJECT_DOCUMENT_BYTES && MAX_PROJECT_DOCUMENT_BYTES - length < 8192);
    let expected = project_digest(&project).unwrap();
    for listener in [Session::host, Session::host_classroom] {
        let (_host, endpoint, code) = start_with(Editor::new(project.clone()).unwrap(), listener);
        let mut peer = join(endpoint, code, None);
        let copy = replica(&mut peer);
        assert_eq!(project_digest(copy.editor().project()).unwrap(), expected);
        let mut too_large = add("trop-long", 0);
        too_large.intent = Intent::AddDevice {
            kind: DeviceKind::Workstation,
            label: Some("a".repeat(sns_collab::MAX_FRAME_BYTES)),
            x: 1.,
            y: 1.,
        };
        assert_eq!(
            peer.send(Action::Submit(too_large)).unwrap_err().code,
            "collab.message_too_large"
        );
    }
}

#[test]
fn a_disconnect_before_reading_the_receipt_requires_an_explicit_join_to_the_current_revision() {
    let (mut host, endpoint, code) = start(Editor::empty());
    let mut first = join(endpoint, code.clone(), None);
    let old = replica(&mut first);
    let mut second = join(endpoint, code.clone(), None);
    let mut observer = replica(&mut second);
    first
        .send(Action::Submit(add("before-disconnect", 0)))
        .unwrap();
    let receipt = waiting(&mut host, |event| match event {
        SessionEvent::Accepted(receipt) => Some(receipt),
        SessionEvent::Closed(code) => panic!("{code}"),
        _ => None,
    });
    drop(first);
    assert_eq!(old.editor().revision(), 0);
    let observed = waiting(&mut second, |event| match event {
        SessionEvent::Accepted(receipt) => Some(receipt),
        SessionEvent::Closed(code) => panic!("{code}"),
        _ => None,
    });
    observer.apply(&observed).unwrap();
    assert_eq!(observed.project_sha256, receipt.project_sha256);
    let mut returned = join(endpoint, code, None);
    let mut current = replica(&mut returned);
    assert_eq!(current.editor().revision(), 1);
    assert_eq!(current.editor().project(), observer.editor().project());

    second.send(Action::Submit(add("after-rejoin", 1))).unwrap();
    let next = waiting(&mut returned, |event| match event {
        SessionEvent::Accepted(receipt) => Some(receipt),
        SessionEvent::Closed(code) => panic!("{code}"),
        _ => None,
    });
    current.apply(&next).unwrap();
    current.apply(&receipt).unwrap();
    assert_eq!(current.editor().revision(), 2);
    assert_eq!(current.editor().project().devices.len(), 2);
}
