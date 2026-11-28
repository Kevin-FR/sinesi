use sns_model::*;
use sns_topology::*;
use std::collections::BTreeSet;
fn id(s: &str) -> Id {
    Id::new(s).unwrap()
}
fn editor() -> Editor {
    Editor::new(serde_json::from_str(include_str!("../../../fixtures/valid/lan.json")).unwrap())
        .unwrap()
}

#[test]
fn routed_ipv6_promotes_only_after_a_valid_edit_and_undo_restores_older_bytes() {
    let original: Project =
        serde_json::from_str(include_str!("../../../fixtures/valid/ipv6-lan.json")).unwrap();
    let mut editor = Editor::new(original.clone()).unwrap();
    let mut host = original.devices[0].clone();
    let mut configuration = host.interfaces[0].ipv6.clone().unwrap();
    configuration.link_local = Some("2001:db8:2::2".parse().unwrap());
    host.interfaces[0].ipv4 = None;
    host.interfaces[0].ipv6 = Some(configuration);
    let lan = original.lan[&host.id].clone();
    assert_eq!(
        editor
            .apply(0, Edit::Configure(Box::new(host.clone()), lan.clone()))
            .unwrap_err()
            .code,
        "ipv6.invalid_link_local"
    );
    assert_eq!(editor.project(), &original);
    host.interfaces[0].ipv6.as_mut().unwrap().link_local = Some("fe80::2".parse().unwrap());
    editor
        .apply(0, Edit::Configure(Box::new(host), lan))
        .unwrap();
    assert_eq!(editor.project().schema_version, J9_EXTENDED_PROJECT_VERSION);
    assert_eq!(
        editor.project().semantic_profile,
        J9_EXTENDED_PROJECT_PROFILE
    );
    editor.undo();
    assert_eq!(
        serde_json::to_vec(editor.project()).unwrap(),
        serde_json::to_vec(&original).unwrap()
    );
}

#[test]
fn switching_configuration_promotes_and_follows_switch_identity_through_edits() {
    let mut editor = editor();
    let original = editor.project().clone();
    let port = id("switch-p0");
    let mut config = SwitchingConfig::default();
    config.ports.insert(
        port.clone(),
        SwitchPortConfig {
            vlan: VlanPort::Access { vid: 0 },
            ..Default::default()
        },
    );
    assert_eq!(
        editor
            .apply(0, Edit::ConfigureSwitching(config.clone()))
            .unwrap_err()
            .code,
        "validation.invalid_vlan"
    );
    assert_eq!(editor.project(), &original);
    assert_eq!(editor.revision(), 0);
    config.ports.get_mut(&port).unwrap().vlan = VlanPort::Access { vid: 20 };
    config.stp = Some(SpanningTreeConfig {
        timers: StpTimers {
            hello_s: 10,
            ..StpTimers::RAPID
        },
        ..Default::default()
    });
    assert_eq!(
        editor
            .apply(0, Edit::ConfigureSwitching(config.clone()))
            .unwrap_err()
            .code,
        "validation.invalid_stp_timers"
    );
    assert_eq!(editor.project(), &original);
    config.stp.as_mut().unwrap().timers = StpTimers::RAPID;
    config
        .stp
        .as_mut()
        .unwrap()
        .priorities
        .insert(id("switch"), 4096);
    editor
        .apply(0, Edit::ConfigureSwitching(config.clone()))
        .unwrap();
    assert_eq!(editor.project().schema_version, J9_PROJECT_VERSION);
    assert_eq!(editor.project().switching.as_ref(), Some(&config));
    editor.undo();
    assert_eq!(editor.project(), &original);
    editor.redo();
    let result = editor
        .apply(
            editor.revision(),
            Edit::Duplicate {
                selection: BTreeSet::from([id("switch")]),
                dx: 40.,
                dy: 40.,
            },
        )
        .unwrap();
    let copy = &result.identities[&id("switch")];
    let switching = editor.project().switching.as_ref().unwrap();
    assert_eq!(
        switching.ports[&result.identities[&port]],
        config.ports[&port]
    );
    assert_eq!(switching.stp.as_ref().unwrap().priority(copy), 4096);
    editor
        .apply(
            editor.revision(),
            Edit::Delete(BTreeSet::from([copy.clone()])),
        )
        .unwrap();
    assert_eq!(editor.project().switching.as_ref(), Some(&config));
    editor
        .apply(
            editor.revision(),
            Edit::ConfigureSwitching(SwitchingConfig::default()),
        )
        .unwrap();
    assert_eq!(editor.project().schema_version, J9_PROJECT_VERSION);
    assert!(editor.project().switching.is_none());
}

#[test]
fn undo_of_first_vlan_edit_restores_version_nine_file_bytes() {
    let project =
        sns_project::parse_project(include_bytes!("../../../fixtures/valid/annotations.json"))
            .unwrap();
    assert_eq!(project.schema_version, 9);
    let mut editor = Editor::new(project.clone()).unwrap();
    let stage = tempfile::tempdir().unwrap();
    let before = stage.path().join("avant.sinesi");
    let promoted = stage.path().join("vlan.sinesi");
    let undone = stage.path().join("annule.sinesi");
    let removed = stage.path().join("sans-vlan.sinesi");
    sns_project::save_project(&before, editor.project()).unwrap();

    let mut switching = SwitchingConfig::default();
    switching.ports.insert(
        id("switch-p0"),
        SwitchPortConfig {
            vlan: VlanPort::Access { vid: 20 },
            ..Default::default()
        },
    );
    editor
        .apply(0, Edit::ConfigureSwitching(switching))
        .unwrap();
    sns_project::save_project(&promoted, editor.project()).unwrap();
    let project_with_vlan = sns_project::load_project(&promoted).unwrap();
    assert_eq!(project_with_vlan.schema_version, J9_PROJECT_VERSION);
    assert_eq!(project_with_vlan.annotations, project.annotations);
    assert!(project_with_vlan.switching.is_some());

    editor.undo();
    sns_project::save_project(&undone, editor.project()).unwrap();
    assert_eq!(sns_project::load_project(&undone).unwrap(), project);
    assert_eq!(
        std::fs::read(&undone).unwrap(),
        std::fs::read(&before).unwrap()
    );

    editor.redo();
    editor
        .apply(
            editor.revision(),
            Edit::ConfigureSwitching(SwitchingConfig::default()),
        )
        .unwrap();
    sns_project::save_project(&removed, editor.project()).unwrap();
    let without_vlan = sns_project::load_project(&removed).unwrap();
    assert_eq!(without_vlan.schema_version, J9_PROJECT_VERSION);
    assert_eq!(without_vlan.annotations, project.annotations);
    assert!(without_vlan.switching.is_none());

    if let Some(output) = std::env::var_os("SNS_RECORD_R_COMPAT_02") {
        let output = std::path::Path::new(&output);
        std::fs::create_dir_all(output).unwrap();
        for path in [before, promoted, undone, removed] {
            std::fs::copy(&path, output.join(path.file_name().unwrap())).unwrap();
        }
    }
}

#[test]
fn group_delete_undo_restores_everything_and_history_branches() {
    let mut e = editor();
    let original = e.project().clone();
    e.apply(
        0,
        Edit::Delete(BTreeSet::from([id("host-a"), id("switch")])),
    )
    .unwrap();
    assert_eq!(e.project().links.len(), 0);
    assert_eq!(e.project().devices.len(), 2);
    e.undo();
    assert_eq!(e.project(), &original);
    assert!(!e.dirty());
    e.redo();
    assert!(e.dirty());
    e.undo();
    e.apply(
        e.revision(),
        Edit::Move(vec![
            Position {
                device_id: id("host-a"),
                x: 15.,
                y: 20.,
            },
            Position {
                device_id: id("host-b"),
                x: 25.,
                y: 30.,
            },
        ]),
    )
    .unwrap();
    assert!(!e.can_redo());
    assert_eq!(e.project().links, original.links);
    e.undo();
    assert_eq!(e.project(), &original);
}
#[test]
fn invalid_commands_are_transactional_and_identity_survives_configuration() {
    let mut e = editor();
    let original = e.project().clone();
    assert!(
        e.apply(1, Edit::Delete(BTreeSet::from([id("host-a")])))
            .is_err()
    );
    assert!(
        e.apply(
            0,
            Edit::Connect {
                a: id("host-a-p0"),
                b: id("switch-p5")
            }
        )
        .is_err()
    );
    assert_eq!(e.project(), &original);
    assert_eq!(e.revision(), 0);
    let mut d = original.devices[0].clone();
    d.label = "Renommé".into();
    let id = d.id.clone();
    e.apply(
        0,
        Edit::Configure(
            Box::new(d),
            LanConfig {
                display: DisplayName::Ipv4,
                ..Default::default()
            },
        ),
    )
    .unwrap();
    assert_eq!(e.project().devices[0].id, id);
    assert_eq!(
        display_label(e.project(), &e.project().devices[0]),
        "192.168.1.2"
    );
    let mut bad = e.project().devices[0].clone();
    bad.interfaces[0].ipv4 = Some(Ipv4Config::Static {
        address: "192.168.1.2".into(),
        prefix_length: 40,
    });
    assert!(
        e.apply(1, Edit::Configure(Box::new(bad), LanConfig::default()))
            .is_err()
    );
}
#[test]
fn palette_round_trip_and_free_port_connection() {
    let mut e = Editor::empty();
    for (n, kind) in [
        DeviceKind::Workstation,
        DeviceKind::Notebook,
        DeviceKind::Switch,
        DeviceKind::Router,
    ]
    .into_iter()
    .enumerate()
    {
        e.apply(
            e.revision(),
            Edit::Add {
                kind,
                x: n as f32 * 100.,
                y: 20.,
            },
        )
        .unwrap();
    }
    let a = e.project().devices[0].interfaces[0].id.clone();
    let b = e.project().devices[2].interfaces[0].id.clone();
    e.apply(e.revision(), Edit::Connect { a, b }).unwrap();
    let encoded = serde_json::to_vec(e.project()).unwrap();
    let decoded: Project = serde_json::from_slice(&encoded).unwrap();
    decoded.validate().unwrap();
    assert_eq!(&decoded, e.project());
    let d = e.project().devices[2].id.clone();
    e.apply(e.revision(), Edit::Disconnect(d)).unwrap();
    assert!(e.project().links.is_empty());
    e.undo();
    assert_eq!(e.project().links.len(), 1);
}
#[test]
fn imported_missing_layout_and_mac_collisions_are_recovered_without_reusing_identity() {
    let mut p: Project =
        serde_json::from_str(include_str!("../../../fixtures/valid/lan.json")).unwrap();
    p.layout.devices.clear();
    p.devices[0].interfaces[0].mac = "02:00:00:00:00:02".into();
    let mut e = Editor::new(p).unwrap();
    assert_eq!(e.project().layout.devices.len(), 4);
    assert!(e.dirty());
    assert!(
        e.apply(
            0,
            Edit::Add {
                kind: DeviceKind::Switch,
                x: f32::NAN,
                y: 0.
            }
        )
        .is_err()
    );
    assert_eq!(e.revision(), 0);
    e.apply(
        0,
        Edit::Add {
            kind: DeviceKind::Switch,
            x: 0.,
            y: 0.,
        },
    )
    .unwrap();
    assert_eq!(e.project().devices.last().unwrap().id.as_str(), "device-1");
    e.project().validate().unwrap();
}

#[test]
fn router_interfaces_swap_without_changing_identity_and_resize_is_transactional() {
    let p: Project =
        serde_json::from_str(include_str!("../../../fixtures/valid/routed.json")).unwrap();
    let mut editor = Editor::new(p.clone()).unwrap();
    let router = Id::new("r1").unwrap();
    let a = Id::new("r1-p0").unwrap();
    let b = Id::new("r1-p1").unwrap();
    editor
        .apply(
            0,
            Edit::SwapInterfaces {
                device: router.clone(),
                a: a.clone(),
                b: b.clone(),
            },
        )
        .unwrap();
    assert_eq!(editor.project().devices, p.devices);
    assert_eq!(editor.project().links[0].endpoints[1], b);
    assert_eq!(editor.project().links[2], p.links[2]);
    editor.undo();
    assert_eq!(editor.project(), &p);
    editor
        .apply(
            editor.revision(),
            Edit::ResizeInterfaces {
                device: router.clone(),
                count: 4,
            },
        )
        .unwrap();
    assert_eq!(
        editor.project().device(&router).unwrap().interfaces.len(),
        4
    );
    editor
        .apply(
            editor.revision(),
            Edit::ResizeInterfaces {
                device: router.clone(),
                count: 2,
            },
        )
        .unwrap();
    let before = editor.project().clone();
    assert!(
        editor
            .apply(
                editor.revision(),
                Edit::ResizeInterfaces {
                    device: router.clone(),
                    count: 1
                }
            )
            .is_err()
    );
    assert_eq!(*editor.project(), before);
    let mut p = before.clone();
    p.devices
        .iter_mut()
        .find(|d| d.id == router)
        .unwrap()
        .network
        .routes
        .push(StaticRoute {
            network: "198.51.100.0".parse().unwrap(),
            prefix: 24,
            gateway: None,
            interface: a,
        });
    assert!(p.validate().is_ok());
}
#[test]
fn home_router_has_persistent_lan_wan_roles_and_no_profile_downgrade() {
    let mut editor = Editor::empty();
    editor
        .apply(
            editor.revision(),
            Edit::Add {
                kind: DeviceKind::Gateway,
                x: 10.,
                y: 20.,
            },
        )
        .unwrap();
    let host = &editor.project().devices[0];
    let roles = host.network.gateway.clone().unwrap();
    assert_eq!(host.interfaces.len(), 2);
    assert_eq!(host.interfaces[0].id, roles.lan);
    assert_eq!(host.interfaces[1].id, roles.wan);
    assert_eq!(host.interfaces[1].ipv4, Some(sns_model::Ipv4Config::Dhcp));
    assert_eq!(editor.project().schema_version, 6);
    assert!(
        host.applications.iter().any(
            |a| matches!(&a.service,Some(sns_model::ServiceConfig::Http(c)) if c.administration)
        )
    );
    let saved = serde_json::to_vec(editor.project()).unwrap();
    let reloaded: sns_model::Project = serde_json::from_slice(&saved).unwrap();
    reloaded.validate().unwrap();
    assert_eq!(
        reloaded.devices[0].network.gateway.as_ref().unwrap(),
        &roles
    );
    editor
        .apply(
            editor.revision(),
            Edit::Add {
                kind: DeviceKind::Router,
                x: 50.,
                y: 40.,
            },
        )
        .unwrap();
    assert_eq!(editor.project().schema_version, 6);
    editor.undo();
    assert_eq!(editor.project().devices.len(), 1);
    editor.redo();
    assert_eq!(editor.project().devices.len(), 2);
}

#[test]
fn presentation_is_reversible_and_runtime_merge_preserves_local_topology_values() {
    let mut e = editor();
    let original = e.project().clone();
    e.apply(
        0,
        Edit::SetSymbol {
            device: id("switch"),
            symbol: Some(DeviceSymbol::Cloud),
        },
    )
    .unwrap();
    assert_eq!(e.project().schema_version, 8);
    let cloud = e.project().clone();
    e.undo();
    assert_eq!(e.project(), &original);
    e.redo();
    assert_eq!(e.project(), &cloud);
    let mut source = original
        .with_symbol(&id("switch"), Some(DeviceSymbol::Cloud))
        .unwrap();
    source
        .devices
        .iter_mut()
        .find(|d| d.id == id("host-a"))
        .unwrap()
        .label = "Old runtime name".into();
    let current = e.project().device(&id("host-a")).unwrap().clone();
    let mut changed = current;
    changed.label = "Local design name".into();
    e.apply(
        e.revision(),
        Edit::Configure(Box::new(changed), LanConfig::default()),
    )
    .unwrap();
    e.accept_runtime(source, &BTreeSet::from([id("switch")]))
        .unwrap();
    assert_eq!(
        e.project().device(&id("host-a")).unwrap().label,
        "Local design name"
    );
    assert_eq!(
        e.project().lan[&id("switch")].symbol,
        Some(DeviceSymbol::Cloud)
    );
}

#[test]
fn ipv6_configuration_promotes_the_project_and_preserves_transactionality() {
    let mut editor = editor();
    let original = editor.project().clone();
    let released = serde_json::to_value(&original).unwrap();
    let released_schema: serde_json::Value =
        serde_json::from_str(include_str!("../../../contracts/project-lan.schema.json")).unwrap();
    assert!(
        jsonschema::validator_for(&released_schema)
            .unwrap()
            .is_valid(&released)
    );
    assert!(
        released["devices"][0]["interfaces"][0]
            .get("ipv6")
            .is_none()
    );

    let source = include_bytes!("../../../fixtures/valid/ipv6-lan.json");
    let fixture = sns_project::parse_project(source).unwrap();
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../../contracts/project-j9.schema.json")).unwrap();
    let validator = jsonschema::options()
        .should_validate_formats(true)
        .build(&schema)
        .unwrap();
    assert!(validator.is_valid(&serde_json::from_slice(source).unwrap()));
    let invalid = include_bytes!("../../../fixtures/invalid/ipv6-prefix.json");
    assert!(!validator.is_valid(&serde_json::from_slice(invalid).unwrap()));
    assert!(sns_project::parse_project(invalid).is_err());

    let host_a = id("host-a");
    let host_b = id("host-b");
    let device = fixture.device(&host_a).unwrap().clone();
    let expected_local = "fe80::ff:fe00:1".parse().unwrap();
    assert_eq!(device.interfaces[0].ipv6_link_local(), Some(expected_local));

    let mut unpromoted = original.clone();
    unpromoted.devices[0] = device.clone();
    assert_eq!(
        unpromoted.validate().unwrap_err().code,
        "project.unsupported_version"
    );
    assert!(
        editor
            .apply(
                0,
                Edit::Configure(Box::new(device.clone()), original.lan[&host_a].clone())
            )
            .is_ok()
    );
    assert_eq!(editor.project().schema_version, J9_PROJECT_VERSION);
    assert_eq!(editor.project().semantic_profile, J9_PROJECT_PROFILE);

    let before = editor.project().clone();
    let revision = editor.revision();
    let mut duplicate = before.device(&host_b).unwrap().clone();
    duplicate.interfaces[0].ipv6 = device.interfaces[0].ipv6.clone();
    assert_eq!(
        editor
            .apply(
                revision,
                Edit::Configure(Box::new(duplicate), original.lan[&host_b].clone())
            )
            .unwrap_err()
            .code,
        "validation.duplicate_ipv6"
    );
    assert_eq!(editor.project(), &before);
    assert_eq!(editor.revision(), revision);

    for (value, code) in [
        ("fe80::10", "validation.reserved_ipv6"),
        ("2001:db8:1::2", "validation.duplicate_ipv6"),
    ] {
        let mut configured = serde_json::to_value(&fixture).unwrap();
        configured["devices"][1]["interfaces"][0]["ipv6"]["addresses"][0]["address"] = value.into();
        let project: Project = serde_json::from_value(configured).unwrap();
        assert_eq!(project.validate().unwrap_err().code, code);
    }

    let mut canonical = serde_json::to_value(&fixture).unwrap();
    canonical["devices"][0]["interfaces"][0]["ipv6"]["addresses"][0] =
        serde_json::json!({"address": "2001:0DB8:0001:0:0:0:0:2"});
    let project = sns_project::parse_project(&serde_json::to_vec(&canonical).unwrap()).unwrap();
    assert_eq!(
        serde_json::to_value(&project).unwrap()["devices"][0]["interfaces"][0]["ipv6"]["addresses"]
            [0],
        serde_json::json!({"address": "2001:db8:1::2", "prefix_length": 64})
    );

    let copy = editor
        .apply(
            revision,
            Edit::Duplicate {
                selection: BTreeSet::from([host_a]),
                dx: 300.,
                dy: 0.,
            },
        )
        .unwrap();
    let copy_port = &editor
        .project()
        .device(copy.created.iter().next().unwrap())
        .unwrap()
        .interfaces[0];
    assert!(copy_port.ipv6.as_ref().unwrap().addresses.is_empty());
    assert_ne!(copy_port.ipv6_link_local(), Some(expected_local));

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lab.sinesi");
    sns_project::save_project(&path, editor.project()).unwrap();
    assert_eq!(&sns_project::load_project(&path).unwrap(), editor.project());
}
