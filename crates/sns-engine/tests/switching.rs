use sns_engine::{Engine, Limits};
use sns_model::*;
use std::collections::BTreeSet;

fn id(value: &str) -> Id {
    Id::new(value).unwrap()
}

fn project(source: &str) -> Project {
    serde_json::from_str(source).unwrap()
}

fn record_trace(engine: &Engine, name: &str) {
    if let Some(dir) = std::env::var_os("SNS_RECORD_S24") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{name}.jsonl")), engine.canonical_trace()).unwrap();
    }
}
fn ping(engine: &mut Engine, flow: &str, target: &str) {
    engine
        .command(CommandEnvelope {
            api_version: 1,
            command_id: id(flow),
            project_id: engine.project().project_id.clone(),
            expected_revision: Decimal(engine.revision()),
            run_id: engine.run_id().clone(),
            command: Command::Ping {
                source: id("host-a"),
                destination: target.to_owned(),
                ttl: 64,
            },
        })
        .unwrap();
}

#[test]
fn router_subinterfaces_route_over_one_tagged_cable() {
    let mut project = project(include_str!(
        "../../../fixtures/valid/vlan-router-on-stick.json"
    ));
    let mut e = Engine::from_project(project.clone(), 42, Limits::default()).unwrap();
    ping(&mut e, "stick", "192.168.20.2");
    e.run(1_000, Some(2_000_000)).unwrap();
    assert!(e.trace().iter().any(|fact| fact.kind == "icmp.echo.reply"));
    let tags: BTreeSet<_> = e
        .trace()
        .iter()
        .filter(|fact| fact.device_id == id("r1") && fact.kind == "ethernet.sent")
        .map(|fact| {
            assert_eq!(fact.payload["interface"], "r1-trunk");
            assert_eq!(fact.event_schema_version, 13);
            fact.payload["frame"]["vlan"].as_u64().unwrap()
        })
        .collect();
    assert_eq!(tags, BTreeSet::from([10, 20]));
    for (logical, vid) in [("r1-p0", 10), ("r1-p1", 20)] {
        assert!(e.trace().iter().any(|fact| {
            fact.kind == "vlan.tag_removed"
                && fact
                    .payload
                    .get("logical_interface")
                    .and_then(serde_json::Value::as_str)
                    == Some(logical)
                && fact.payload["vlan"] == vid
        }));
    }
    assert!(e.trace().iter().any(|fact| fact.kind == "ipv4.forwarded"));
    assert_eq!(
        e.checkpoint().unwrap().restore().unwrap().canonical_trace(),
        e.canonical_trace()
    );

    // An unconfigured tag must neither reach a router subinterface nor be considered native.
    project
        .switching
        .as_mut()
        .unwrap()
        .router_subinterfaces
        .get_mut(&id("r1-p0"))
        .unwrap()
        .vid = 30;
    let mut e = Engine::from_project(project, 42, Limits::default()).unwrap();
    ping(&mut e, "wrong-tag", "192.168.20.2");
    e.run(1_000, Some(2_000_000)).unwrap();
    assert!(!e.trace().iter().any(|fact| fact.kind == "icmp.echo.reply"));
    assert!(e.trace().iter().any(|fact| fact.kind == "vlan.dropped"
        && fact.device_id == id("r1")
        && fact.payload["frame"]["vlan"] == 10));
}

#[test]
fn loop_demo_spends_one_budget_across_all_copies_of_a_frame() {
    let mut project = project(include_str!("../../../fixtures/valid/stp-triangle.json"));
    promote_extended_j9(&mut project);
    let config = project.switching.as_mut().unwrap();
    config.stp = None;
    config.loop_demo = true;
    let mut e = Engine::from_project(project.clone(), 42, Limits::default()).unwrap();
    ping(&mut e, "loop-demo", "192.168.1.10");
    e.run(1_000, Some(2_000_000)).unwrap();
    let frames: Vec<_> = e
        .trace()
        .iter()
        .filter(|fact| fact.kind == "ethernet.sent")
        .collect();
    assert!(
        (8..=24).contains(&frames.len()),
        "{} transits",
        frames.len()
    );
    let original = &frames[0].payload["frame"]["frame_id"];
    assert!(
        frames
            .iter()
            .all(|fact| &fact.payload["frame"]["frame_id"] == original)
    );
    assert!(
        e.trace()
            .iter()
            .filter(|fact| fact.kind == "ethernet.received" && fact.device_id == id("switch-a"))
            .count()
            > 1
    );
    assert!(e.trace().iter().any(|fact| fact.kind == "ethernet.dropped"
        && fact.payload["reason"] == "switch.demo_limit"
        && fact.event_schema_version == 13));
    assert!(!e.trace().iter().any(|fact| {
        fact.payload
            .get("reason")
            .is_some_and(|reason| reason == "switch.loop_detected")
    }));

    let mut modem: Project =
        self::project(include_str!("../../../fixtures/valid/modem-connect.json"));
    promote_extended_j9(&mut modem);
    modem.switching = project.switching;
    assert_eq!(
        modem.validate().unwrap_err().code,
        "switch.demo_incompatible"
    );
}

#[test]
fn rstp_uses_agreement_and_synchronization_then_moves_to_the_alternate_path() {
    let project = project(include_str!("../../../fixtures/valid/rstp-triangle.json"));
    let mut e = Engine::from_project(project, 42, Limits::default()).unwrap();
    e.run(10_000, Some(50_000)).unwrap();
    let facts = e.trace();
    assert!(facts.iter().any(|fact| fact.kind == "stp.port_state"
        && fact.time_us.0 == 0
        && fact.payload["interface"] == "switch-a-p0"
        && fact.payload["state"] == "forwarding"
        && fact.payload["edge"] == true));
    assert!(facts.iter().any(|fact| fact.kind == "stp.bpdu.received"
        && fact.payload["bpdu"]["type"] == "agreement"
        && fact.event_schema_version == 13));
    let alternate = e
        .network()
        .spanning_tree_ports()
        .into_iter()
        .find(|p| p.interface == id("switch-c-p1"))
        .unwrap();
    assert_eq!(alternate.state, sns_protocols::PortState::Discarding);
    assert_eq!(alternate.role, sns_protocols::PortRole::Alternate);
    ping(&mut e, "before-rstp-cut", "192.168.1.3");
    e.run(10_000, Some(100_000)).unwrap();
    assert!(e.trace().iter().any(|fact| fact.kind == "icmp.echo.reply"));
    e.command(CommandEnvelope {
        api_version: 1,
        command_id: id("rstp-cut"),
        expected_revision: Decimal(e.revision()),
        project_id: e.project().project_id.clone(),
        run_id: e.run_id().clone(),
        command: Command::ConfigureLink {
            link: id("triangle-ca"),
            conditions: LinkConditions {
                delay_us: Decimal(1_000),
                jitter_us: Decimal(0),
                loss_ppm: 1_000_000,
            },
        },
    })
    .unwrap();
    e.run(10_000, Some(7_100_000)).unwrap();
    ping(&mut e, "after-rstp-cut", "192.168.1.3");
    e.run(10_000, Some(7_400_000)).unwrap();
    assert!(
        e.trace()
            .iter()
            .any(|fact| fact.kind == "icmp.echo.reply"
                && fact.correlation_id == id("after-rstp-cut"))
    );
    let path = e.network().spanning_tree_ports();
    assert!(path.iter().any(
        |p| p.interface == id("switch-c-p1") && p.state == sns_protocols::PortState::Forwarding
    ));
    assert_eq!(
        e.checkpoint().unwrap().restore().unwrap().canonical_trace(),
        e.canonical_trace()
    );
}

#[test]
fn access_ports_confine_arp_and_learning_to_each_vlan() {
    let mut engine = Engine::from_project(
        project(include_str!("../../../fixtures/valid/vlan-access.json")),
        42,
        Limits::default(),
    )
    .unwrap();
    ping(&mut engine, "same-vlan", "192.168.1.3");
    ping(&mut engine, "different-vlan", "192.168.1.4");
    engine.run(10_000, Some(4_000_000)).unwrap();
    assert!(
        engine
            .trace()
            .iter()
            .any(|fact| fact.kind == "icmp.echo.reply" && fact.correlation_id == id("same-vlan"))
    );
    assert!(engine.trace().iter().any(|fact| fact.kind == "icmp.error"
        && fact.correlation_id == id("different-vlan")
        && fact.payload["reason"] == "arp.timeout"));
    assert!(
        !engine
            .trace()
            .iter()
            .any(|fact| fact.kind == "ethernet.received"
                && matches!(fact.device_id.as_str(), "host-c" | "host-d"))
    );
    let vlans: BTreeSet<_> = engine
        .network()
        .sat
        .keys()
        .map(|key| key.fields().1)
        .collect();
    assert_eq!(vlans, BTreeSet::from([Some(10)]));
    assert!(
        engine
            .trace()
            .iter()
            .any(|fact| fact.kind == "switch.sat.learned"
                && fact.payload.get("vlan") == Some(&serde_json::json!(10))
                && fact.event_schema_version == 12)
    );
    assert!(!engine.trace().iter().any(|fact| {
        fact.payload
            .get("frame")
            .is_some_and(|frame| frame.get("vlan").is_some())
    }));
    engine.checkpoint().unwrap().restore().unwrap();
    record_trace(&engine, "access");
}

#[test]
fn trunk_carries_a_single_tag_and_rejects_an_unlisted_vlan() {
    let original = project(include_str!("../../../fixtures/valid/vlan-trunk.json"));
    let mut engine = Engine::from_project(original.clone(), 42, Limits::default()).unwrap();
    ping(&mut engine, "tagged", "192.168.1.3");
    engine.run(10_000, Some(4_000_000)).unwrap();
    assert!(
        engine
            .trace()
            .iter()
            .any(|fact| fact.kind == "icmp.echo.reply")
    );
    let tagged: Vec<_> = engine
        .trace()
        .iter()
        .filter(|fact| {
            fact.payload
                .get("frame")
                .is_some_and(|frame| frame.get("vlan").is_some())
        })
        .collect();
    assert!(!tagged.is_empty());
    assert!(tagged.iter().all(|fact| {
        fact.payload["frame"]["vlan"] == 10
            && matches!(
                fact.payload["interface"].as_str(),
                Some("switch-a-p2" | "switch-b-p2")
            )
            && fact.event_schema_version == 12
    }));
    record_trace(&engine, "trunk");

    let mut blocked = original;
    let config = blocked
        .switching
        .as_mut()
        .unwrap()
        .ports
        .get_mut(&id("switch-a-p2"))
        .unwrap();
    config.vlan = VlanPort::Trunk {
        allowed: vec![1, 20],
        native: 1,
    };
    let mut engine = Engine::from_project(blocked, 42, Limits::default()).unwrap();
    ping(&mut engine, "blocked", "192.168.1.3");
    engine.run(10_000, Some(4_000_000)).unwrap();
    assert!(engine.trace().iter().any(|fact| fact.kind == "vlan.dropped"
        && fact.payload["reason"] == "vlan.not_allowed"
        && fact.payload["interface"] == "switch-a-p2"));
    assert!(
        !engine
            .trace()
            .iter()
            .any(|fact| fact.kind == "icmp.echo.reply")
    );
    record_trace(&engine, "trunk-refuse");
}

#[test]
fn a_native_mismatch_is_visible_and_uses_the_receiving_port_vlan() {
    let mut project = project(include_str!("../../../fixtures/valid/vlan-trunk.json"));
    let config = project.switching.as_mut().unwrap();
    config.ports.get_mut(&id("switch-a-p2")).unwrap().vlan = VlanPort::Trunk {
        allowed: vec![1, 10, 20],
        native: 10,
    };
    config.ports.get_mut(&id("switch-b-p2")).unwrap().vlan = VlanPort::Trunk {
        allowed: vec![1, 10, 20],
        native: 20,
    };
    let mut engine = Engine::from_project(project, 42, Limits::default()).unwrap();
    ping(&mut engine, "native-mismatch", "192.168.1.3");
    engine.run(10_000, Some(4_000_000)).unwrap();
    assert!(
        engine
            .trace()
            .iter()
            .any(|fact| fact.kind == "vlan.native_mismatch"
                && fact.payload["vlan"] == 10
                && fact.payload["peer_vlan"] == 20)
    );
    assert!(engine.trace().iter().any(|fact| {
        fact.kind == "ethernet.received"
            && fact.device_id == id("host-d")
            && fact.payload["frame"].get("vlan").is_none()
            && fact.payload["frame"]["payload"]["protocol"] == "arp"
    }));
    assert!(
        engine
            .network()
            .sat
            .keys()
            .any(|key| key.fields() == (&id("switch-b"), Some(20), "02:00:00:00:00:01"))
    );
    assert!(
        !engine
            .trace()
            .iter()
            .any(|fact| fact.kind == "icmp.echo.reply")
    );
    record_trace(&engine, "natif-discordant");
}

#[test]
fn router_joins_two_access_vlans_using_two_physical_interfaces() {
    let mut project = project(include_str!("../../../fixtures/valid/vlan-access.json"));
    let mut routed = self::project(include_str!("../../../fixtures/valid/routed.json"));
    let mut router = routed.devices.remove(1);
    router.network.routes.clear();
    for (host, address, gateway) in [
        ("host-a", "192.168.10.2", "192.168.10.1"),
        ("host-c", "192.168.20.2", "192.168.20.1"),
    ] {
        let host = project
            .devices
            .iter_mut()
            .find(|d| d.id == id(host))
            .unwrap();
        host.interfaces[0].ipv4 = Some(Ipv4Config::Static {
            address: address.into(),
            prefix_length: 24,
        });
        host.network.default_gateway = Some(gateway.into());
    }
    let port10 = router.interfaces[0].id.clone();
    let port20 = router.interfaces[1].id.clone();
    project.devices.push(router);
    let switch = project
        .devices
        .iter_mut()
        .find(|d| d.id == id("switch-a"))
        .unwrap();
    for (index, (vlan, port)) in [(10, port10), (20, port20)].into_iter().enumerate() {
        let id = id(&format!("router-access-{vlan}"));
        let mut nic = switch.interfaces[0].clone();
        nic.id = id.clone();
        nic.mac = format!("02:00:ab:00:00:0{index}");
        switch.interfaces.push(nic);
        project.switching.as_mut().unwrap().ports.insert(
            id.clone(),
            SwitchPortConfig {
                vlan: VlanPort::Access { vid: vlan },
                ..Default::default()
            },
        );
        project.links.push(Link {
            id: Id::new(format!("route-{vlan}")).unwrap(),
            endpoints: [id, port],
            latency_us: Decimal(1000),
            jitter_us: Decimal(0),
        });
    }
    let mut engine = Engine::from_project(project, 42, Limits::default()).unwrap();
    ping(&mut engine, "inter-vlan", "192.168.20.2");
    engine.run(10_000, Some(4_000_000)).unwrap();
    assert!(
        engine
            .trace()
            .iter()
            .any(|fact| fact.kind == "icmp.echo.reply")
    );
    assert!(
        engine
            .trace()
            .iter()
            .any(|fact| fact.kind == "ethernet.received"
                && fact.device_id == id("host-c")
                && fact.payload["frame"]["payload"]["ttl"] == 63)
    );
    record_trace(&engine, "routage-inter-vlan");
}

#[test]
fn stp_triangle_elects_a_root_and_forwards_after_two_delays() {
    let original = project(include_str!("../../../fixtures/valid/stp-triangle.json"));
    for (preferred, root_mac) in [(false, 0x0200_aa00_0100u64), (true, 0x0200_aa00_0300u64)] {
        let mut project = original.clone();
        if preferred {
            project
                .switching
                .as_mut()
                .unwrap()
                .stp
                .as_mut()
                .unwrap()
                .priorities
                .insert(id("switch-c"), 4096);
        }
        let mut engine = Engine::from_project(project, 42, Limits::default()).unwrap();
        ping(&mut engine, "too-early", "192.168.1.3");
        engine.run(20_000, Some(8_000_000)).unwrap();
        for device in ["switch-a", "switch-b", "switch-c"] {
            let last_root = engine
                .trace()
                .iter()
                .rfind(|event| event.kind == "stp.root_changed" && event.device_id == id(device))
                .unwrap();
            assert_eq!(last_root.payload["root"]["mac"], root_mac, "{device}");
        }
        if !preferred {
            assert!(
                engine
                    .trace()
                    .iter()
                    .any(|event| event.kind == "stp.port_state"
                        && event.payload["interface"] == "switch-c-p1"
                        && event.payload["role"] == "blocked"
                        && event.payload["state"] == "blocking")
            );
        }
        assert!(engine.trace().iter().any(|event| {
            event.kind == "stp.port_state"
                && event.payload["state"] == "forwarding"
                && event.payload["interface"] == "switch-a-p0"
                && event.time_us.0 == 8_000_000
        }));
        assert!(
            !engine
                .trace()
                .iter()
                .any(|event| event.kind == "icmp.echo.reply")
        );
        assert!(engine.trace().iter().any(|event| {
            event.kind == "ethernet.sent"
                && event.payload["frame"]["payload"]["protocol"] == "bpdu"
                && event.payload["frame"].get("ether_type").is_none()
                && event.payload["frame"].get("vlan").is_none()
                && event.payload["frame"]["llc"]["dsap"] == 66
        }));
        ping(&mut engine, "after-stp", "192.168.1.3");
        engine.run(20_000, Some(10_000_000)).unwrap();
        assert!(engine.trace().iter().any(
            |event| event.kind == "icmp.echo.reply" && event.correlation_id == id("after-stp")
        ));
        assert!(!engine.trace().iter().any(|event| {
            event
                .payload
                .get("reason")
                .is_some_and(|reason| reason == "switch.loop_detected")
        }));
        engine.checkpoint().unwrap().restore().unwrap();
        if !preferred {
            record_trace(&engine, "stp-triangle");
        }
    }
}

#[test]
fn stp_root_link_failure_reconverges_at_virtual_deadlines() {
    let project = project(include_str!("../../../fixtures/valid/stp-triangle.json"));
    let ping = || Command::Ping {
        source: id("host-a"),
        destination: "192.168.1.3".into(),
        ttl: 64,
    };
    let action = |name, time, command| NetworkAction {
        id: id(name),
        at_us: Decimal(time),
        command,
    };
    let scenario = Scenario {
        scenario_schema_version: 2,
        project,
        seed: Decimal(42),
        actions: vec![],
        prototype_servers: vec![],
        network_actions: vec![
            action("before-cut", 22_100_000, ping()),
            action(
                "cut",
                22_500_000,
                Command::ConfigureLink {
                    link: id("triangle-ca"),
                    conditions: LinkConditions {
                        delay_us: Decimal(1000),
                        jitter_us: Decimal(0),
                        loss_ppm: 1_000_000,
                    },
                },
            ),
            action("during-cut", 30_000_000, ping()),
            action("after-cut", 41_200_000, ping()),
        ],
    };
    let mut full = Engine::new(scenario.clone(), None, Limits::default()).unwrap();
    full.run(20_000, Some(44_000_000)).unwrap();
    let reply = |flow| {
        full.trace()
            .iter()
            .any(|event| event.kind == "icmp.echo.reply" && event.correlation_id == id(flow))
    };
    assert!(reply("before-cut"));
    assert!(!reply("during-cut"));
    assert!(reply("after-cut"));
    let expires = full
        .trace()
        .iter()
        .find(|e| {
            e.kind == "stp.bpdu.expired"
                && e.device_id == id("switch-c")
                && e.payload["interface"] == "switch-c-p2"
                && e.time_us.0 > 22_500_000
        })
        .unwrap();
    assert_eq!(expires.time_us.0, 28_001_000);
    let forwarding = full
        .trace()
        .iter()
        .find(|e| {
            e.kind == "stp.port_state"
                && e.payload["interface"] == "switch-c-p1"
                && e.payload["role"] == "root"
                && e.payload["state"] == "forwarding"
        })
        .unwrap();
    assert_eq!(forwarding.time_us.0, 36_001_000);
    assert!(full.trace().iter().any(|e| e.kind == "stp.bpdu.received"
        && e.payload["bpdu"]["type"] == "topology_change"
        && e.time_us.0 >= 36_001_000));
    assert!(
        full.trace()
            .iter()
            .any(|e| e.kind == "stp.sat.shortened" && e.time_us.0 >= 36_001_000)
    );

    let exact = full.canonical_trace();
    for stride in [250_000, 4_000_000] {
        let mut chunked = Engine::new(scenario.clone(), None, Limits::default()).unwrap();
        for bound in (0..=44_000_000).step_by(stride) {
            chunked.run(20_000, Some(bound)).unwrap();
        }
        assert_eq!(chunked.canonical_trace(), exact);
    }
    let mut single = Engine::new(scenario, None, Limits::default()).unwrap();
    while single.run(1, Some(44_000_000)).unwrap().processed_events > 0 {}
    assert_eq!(single.canonical_trace(), exact);
    record_trace(&full, "stp-reconvergence");
    for _ in 0..10 {
        let old = full.run_id().clone();
        full.stop().unwrap();
        assert_eq!(full.pending(), 0);
        full.restart().unwrap();
        assert_ne!(full.run_id(), &old);
        assert!(full.trace().is_empty());
        full.run(20_000, Some(8_000_000)).unwrap();
        assert!(
            full.trace()
                .iter()
                .any(|event| event.kind == "stp.port_state"
                    && event.payload["interface"] == "switch-a-p0"
                    && event.payload["state"] == "forwarding"
                    && event.time_us.0 == 8_000_000)
        );
    }
}
