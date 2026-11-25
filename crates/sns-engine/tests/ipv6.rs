use sns_engine::{Engine, Limits};
use sns_model::*;
use std::net::Ipv6Addr;

fn id(value: &str) -> Id {
    Id::new(value).unwrap()
}

fn engine() -> Engine {
    Engine::from_project(
        serde_json::from_str(include_str!("../../../fixtures/valid/ipv6-lan.json")).unwrap(),
        42,
        Limits::default(),
    )
    .unwrap()
}

fn apply(engine: &mut Engine, name: &str, command: Command) -> Result<(), Diagnostic> {
    engine.command(CommandEnvelope {
        api_version: 1,
        command_id: id(name),
        project_id: engine.project().project_id.clone(),
        expected_revision: Decimal(engine.revision()),
        run_id: engine.run_id().clone(),
        command,
    })
}

fn ping(source: &str, destination: &str) -> Command {
    Command::PingV6 {
        source: id(source),
        destination: destination.parse().unwrap(),
        hop_limit: 64,
        interface: None,
    }
}

#[test]
fn terminal_uses_the_dual_stack_and_reads_the_live_neighbor_cache() {
    let mut engine = engine();
    let device = id("host-a");
    let application = id("term");
    apply(
        &mut engine,
        "install",
        Command::App {
            device: device.clone(),
            command: AppCommand::Install {
                application: application.clone(),
                software: Software::Terminal,
            },
        },
    )
    .unwrap();
    let terminal = |engine: &mut Engine, command_id, line: &str| {
        apply(
            engine,
            command_id,
            Command::App {
                device: device.clone(),
                command: AppCommand::Terminal {
                    application: application.clone(),
                    line: line.to_owned(),
                },
            },
        )
        .unwrap();
    };
    terminal(&mut engine, "show-addresses", "ipconfig");
    terminal(&mut engine, "ping-v4", "ping -c 1 192.168.1.3");
    engine.run(10_000, Some(3_500_000)).unwrap();
    terminal(
        &mut engine,
        "ping-v6",
        "ping -c 1 -i host-a-p0 2001:db8:1::3",
    );
    engine.run(10_000, Some(7_000_000)).unwrap();
    terminal(&mut engine, "show-neighbors", "ndp");
    terminal(&mut engine, "ping-missing", "ping -c 1 2001:db8:1::99");
    engine.run(10_000, Some(11_000_000)).unwrap();
    terminal(&mut engine, "clear-neighbors", "ndp -d");
    terminal(&mut engine, "show-cleared", "ndp");
    let hosts = engine.apps().views(engine.project());
    let terminal_view = hosts
        .iter()
        .find(|host| host.device == device)
        .unwrap()
        .applications
        .iter()
        .find(|app| app.id == application)
        .unwrap();
    let lines = serde_json::to_value(terminal_view).unwrap();
    let lines = lines["lines"].as_array().unwrap();
    for source in ["192.168.1.3", "2001:db8:1::3"] {
        assert!(
            lines
                .iter()
                .any(|line| line["key"] == "ping_reply" && line["params"]["source"] == source)
        );
    }
    assert!(
        lines
            .iter()
            .any(|line| line["value"]["interfaces"][0]["ipv6_link_local"] == "fe80::ff:fe00:1")
    );
    assert!(lines.iter().any(|line| {
        let row = &line["value"]["neighbors"][0];
        row["interface"] == "host-a-p0" && row["address"] == "2001:db8:1::3"
    }));
    assert!(
        lines
            .iter()
            .any(|line| line["diagnostic"]["code"] == "ndp.timeout"
                && line["diagnostic"]["target"] == "2001:db8:1::99")
    );
    assert!(
        lines
            .iter()
            .any(|line| line["value"]["neighbors"] == serde_json::json!([]))
    );
    assert!(
        engine
            .network()
            .neighbors()
            .keys()
            .all(|(port, _)| port != &id("host-a-p0"))
    );
}

#[test]
fn double_stack_lan_resolves_one_multicast_neighbor_for_two_probes() {
    let exercise = || {
        let mut engine = engine();
        apply(
            &mut engine,
            "v4",
            Command::Ping {
                source: id("host-a"),
                destination: "192.168.1.3".into(),
                ttl: 64,
            },
        )
        .unwrap();
        apply(&mut engine, "v6-first", ping("host-a", "2001:db8:1::3")).unwrap();
        apply(&mut engine, "v6-second", ping("host-a", "2001:db8:1::3")).unwrap();
        engine.run(10_000, Some(50_000)).unwrap();
        assert!(!engine.network().arp.is_empty());
        assert_eq!(engine.network().neighbors().len(), 2);
        assert!(
            engine
                .trace()
                .iter()
                .any(|fact| fact.kind == "icmp.echo.reply")
        );
        let solicitations: Vec<_> = engine
            .trace()
            .iter()
            .filter(|fact| fact.kind == "ndp.solicitation.sent")
            .collect();
        assert_eq!(solicitations.len(), 1);
        assert_eq!(solicitations[0].payload["destination"], "ff02::1:ff00:3");
        assert_eq!(solicitations[0].event_schema_version, 12);
        assert!(engine.trace().iter().any(|fact| {
            fact.kind == "ethernet.filtered"
                && fact.device_id == id("host-c")
                && fact.payload["reason"] == "ipv6.other_destination"
        }));
        for correlation in ["v6-first", "v6-second"] {
            assert!(engine.trace().iter().any(|fact| {
                fact.correlation_id == id(correlation)
                    && fact.kind == "icmpv6.echo.reply"
                    && fact.payload["source"] == "2001:db8:1::3"
            }));
        }
        assert!(engine.trace().iter().any(|fact| {
            fact.kind == "ndp.advertisement.sent" && fact.device_id == id("host-b")
        }));
        engine.canonical_trace()
    };
    assert_eq!(exercise(), exercise());
}

#[test]
fn timeout_loopback_and_invalid_hop_limit_have_distinct_outcomes() {
    let mut engine = engine();
    apply(&mut engine, "loop", ping("host-a", "::1")).unwrap();
    assert!(
        engine
            .trace()
            .iter()
            .any(|fact| { fact.kind == "icmpv6.echo.reply" && fact.payload["loopback"] == true })
    );
    assert!(
        !engine
            .trace()
            .iter()
            .any(|fact| fact.kind.starts_with("ethernet."))
    );

    let mut invalid = ping("host-a", "2001:db8:1::3");
    if let Command::PingV6 { hop_limit, .. } = &mut invalid {
        *hop_limit = 0;
    }
    assert_eq!(
        apply(&mut engine, "invalid", invalid).unwrap_err().code,
        "ipv6.hop_limit"
    );
    apply(&mut engine, "absent", ping("host-a", "2001:db8:1::99")).unwrap();
    engine.run(10_000, Some(3_500_000)).unwrap();
    assert!(engine.trace().iter().any(|fact| {
        fact.kind == "icmpv6.error"
            && fact.correlation_id == id("absent")
            && fact.time_us.0 == 1_000_000
            && fact.payload["reason"] == "ndp.timeout"
            && fact.payload["icmp_code"] == 3
    }));
    assert!(
        !engine
            .trace()
            .iter()
            .any(|fact| fact.kind == "icmpv6.echo.timeout")
    );
}

#[test]
fn neighbors_reuse_cache_then_renew_expire_and_purge_at_virtual_times() {
    let mut engine = engine();
    let a = id("host-a");
    let b = id("host-b");
    let a_port = id("host-a-p0");
    let target: Ipv6Addr = "2001:db8:1::3".parse().unwrap();
    let a_key = (a_port, target);
    apply(
        &mut engine,
        "first-echo",
        ping(a.as_str(), &target.to_string()),
    )
    .unwrap();
    engine.run(10_000, Some(100_000)).unwrap();
    let initial_expiry = engine.network().neighbors()[&a_key].expires_us.0;
    apply(
        &mut engine,
        "second-echo",
        ping(a.as_str(), &target.to_string()),
    )
    .unwrap();
    engine.run(10_000, Some(200_000)).unwrap();
    assert_eq!(
        engine
            .trace()
            .iter()
            .filter(|fact| fact.kind == "ndp.solicitation.sent")
            .count(),
        1
    );

    let now = engine.now();
    apply(
        &mut engine,
        "purge-b",
        Command::PurgeNeighbors { device: b.clone() },
    )
    .unwrap();
    assert_eq!(engine.now(), now);
    assert_eq!(engine.network().neighbors().len(), 1);
    apply(&mut engine, "refresh-a", ping(b.as_str(), "2001:db8:1::2")).unwrap();
    engine.run(10_000, Some(300_000)).unwrap();
    let renewed_expiry = engine.network().neighbors()[&a_key].expires_us.0;
    assert!(renewed_expiry > initial_expiry);

    engine.run(10_000, Some(initial_expiry)).unwrap();
    assert!(engine.network().neighbors().contains_key(&a_key));
    engine.run(10_000, Some(renewed_expiry)).unwrap();
    assert!(!engine.network().neighbors().contains_key(&a_key));
    assert!(engine.trace().iter().any(|fact| {
        fact.kind == "ndp.cache.expired" && fact.device_id == a && fact.time_us.0 == renewed_expiry
    }));
}
