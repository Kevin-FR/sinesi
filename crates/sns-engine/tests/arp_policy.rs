use sns_engine::Engine;
use sns_model::*;

fn id(value: &str) -> Id {
    Id::new(value).unwrap()
}

fn binding(port: &str, ip: &str, mac: &str) -> ArpBinding {
    ArpBinding {
        interface: id(port),
        address: ip.parse().unwrap(),
        mac: mac.into(),
    }
}

fn project() -> Project {
    let mut project: Project =
        serde_json::from_slice(include_bytes!("../../../fixtures/valid/lan.json")).unwrap();
    promote_extended_j9(&mut project);
    project
}

fn install(project: &mut Project, device: &str, policy: ArpPolicy) {
    project
        .devices
        .iter_mut()
        .find(|item| item.id == id(device))
        .unwrap()
        .network
        .arp_policy = Some(Box::new(policy));
}

fn ping(project: Project, source: &str, destination: &str) -> Engine {
    let mut engine = Engine::from_project(project, 42, Default::default()).unwrap();
    send_ping(&mut engine, source, destination);
    engine
}

fn send_ping(engine: &mut Engine, source: &str, destination: &str) {
    engine
        .command(CommandEnvelope {
            api_version: 1,
            command_id: id("arp-policy-test"),
            project_id: engine.project().project_id.clone(),
            run_id: engine.run_id().clone(),
            expected_revision: Decimal(engine.revision()),
            command: Command::Ping {
                source: id(source),
                destination: destination.into(),
                ttl: 64,
            },
        })
        .unwrap();
    engine.run(10_000, Some(engine.now() + 2_000_000)).unwrap();
}

#[test]
fn declared_bindings_admit_or_reject_and_observation_contains_metadata() {
    for allowed in [false, true] {
        let mut project = project();
        install(
            &mut project,
            "switch",
            ArpPolicy {
                inspect: true,
                monitor_port: Some(id("switch-p2")),
                bindings: vec![
                    binding(
                        "switch-p0",
                        "192.168.1.2",
                        if allowed {
                            "02:00:00:00:00:01"
                        } else {
                            "02:00:00:00:00:ff"
                        },
                    ),
                    binding("switch-p1", "192.168.1.3", "02:00:00:00:01:01"),
                ],
                ..Default::default()
            },
        );
        let engine = ping(project, "host-a", "192.168.1.3");
        let trace = engine.trace();
        let frame = trace
            .iter()
            .find(|event| event.kind == "arp.protection.observed")
            .unwrap();
        assert_eq!(frame.event_schema_version, 13);
        assert_eq!(frame.payload["observer"], "switch-p2");
        assert!(!frame.payload.contains_key("frame") && !frame.payload.contains_key("payload"));
        assert_eq!(
            trace.iter().any(|event| event.kind == "icmp.echo.reply"),
            allowed
        );
        assert_eq!(
            trace.iter().any(|event| {
                event.kind == "arp.protection.dropped"
                    && event.payload["rule"] == "declared_binding"
            }),
            !allowed
        );
        assert_eq!(
            engine
                .recording()
                .unwrap()
                .replay()
                .unwrap()
                .canonical_trace(),
            engine.canonical_trace()
        );
    }
}

#[test]
fn inspection_accepts_active_leases_of_directly_attached_clients() {
    let mut project: Project =
        serde_json::from_slice(include_bytes!("../../../fixtures/valid/services.json")).unwrap();
    promote_extended_j9(&mut project);
    install(
        &mut project,
        "switch",
        ArpPolicy {
            inspect: true,
            ..Default::default()
        },
    );
    let mut engine = Engine::from_project(project, 42, Default::default()).unwrap();
    engine.run(10_000, Some(1_000_000)).unwrap();
    let address = |port| {
        engine.network().dhcp.assigned[&id(port)]
            .address
            .to_string()
    };
    assert_eq!(address("host-a-p0"), "192.168.1.10");
    let destination = address("host-c-p0");
    send_ping(&mut engine, "host-a", &destination);
    assert!(
        engine
            .trace()
            .iter()
            .any(|event| event.kind == "icmp.echo.reply")
    );
    assert!(
        !engine
            .trace()
            .iter()
            .any(|event| event.kind == "arp.protection.dropped")
    );
}

#[test]
fn static_entries_route_without_resolution_and_report_conflicting_announcements() {
    let mut configured = project();
    install(
        &mut configured,
        "host-a",
        ArpPolicy {
            detect_conflicts: true,
            bindings: vec![binding("host-a-p0", "192.168.1.3", "02:00:00:00:00:ff")],
            ..Default::default()
        },
    );
    let conflict = ping(configured.clone(), "host-b", "192.168.1.2");
    let events = conflict.trace();
    assert!(
        events
            .iter()
            .any(|event| event.kind == "arp.protection.conflict")
    );
    assert!(events.iter().any(|event| {
        event.kind == "arp.protection.dropped" && event.payload["rule"] == "static_binding"
    }));
    assert!(!events.iter().any(|event| {
        event.kind == "arp.cache.learned"
            && event.device_id == id("host-a")
            && event.payload["address"] == "192.168.1.3"
    }));
    install(
        &mut configured,
        "host-a",
        ArpPolicy {
            bindings: vec![binding("host-a-p0", "192.168.1.3", "02:00:00:00:01:01")],
            ..Default::default()
        },
    );
    let direct = ping(configured, "host-a", "192.168.1.3");
    assert!(
        direct
            .trace()
            .iter()
            .any(|event| event.kind == "arp.protection.static")
    );
    assert!(
        direct
            .trace()
            .iter()
            .any(|event| event.kind == "icmp.echo.reply")
    );
    assert!(
        !direct
            .trace()
            .iter()
            .any(|event| event.kind == "arp.request" && event.device_id == id("host-a"))
    );
}
