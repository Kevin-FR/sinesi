//! R-PONT exercises two OS processes and the production adapter, never real ICMP.
use sns_bridge::{Bridge, BridgeEvent, Driver};
use sns_engine::{Engine, Limits};
use sns_model::*;
use std::{
    io::{Read, Write},
    net::{Shutdown, TcpStream},
    path::Path,
    time::{Duration, Instant},
};
fn id(s: &str) -> Id {
    Id::new(s).unwrap()
}
fn project(remote: bool) -> Project {
    let bytes = if remote {
        include_bytes!("../../../fixtures/valid/modem-listen.json").as_slice()
    } else {
        include_bytes!("../../../fixtures/valid/modem-connect.json").as_slice()
    };
    serde_json::from_slice(bytes).unwrap()
}
fn engine(remote: bool) -> Engine {
    Engine::from_project(project(remote), 42, Limits::default()).unwrap()
}

fn tagged_project(remote: bool) -> Project {
    let mut project = project(remote);
    promote_extended_j9(&mut project);
    let switches: Project =
        serde_json::from_str(include_str!("../../../fixtures/valid/vlan-access.json")).unwrap();
    let mut switch = switches.devices.last().unwrap().clone();
    switch.interfaces.truncate(2);
    for (index, port) in switch.interfaces.iter_mut().enumerate() {
        port.mac = format!("02:00:02:00:{}:0{index}", if remote { "01" } else { "00" });
    }
    project.layout.devices.push(Position {
        device_id: switch.id.clone(),
        x: 130.,
        y: 240.,
    });
    project.devices.push(switch);
    project.links[0].endpoints[1] = id("switch-a-p0");
    project.links.push(Link {
        id: id("tagged-link"),
        endpoints: [id("switch-a-p1"), id("modem-port")],
        latency_us: Decimal(1_000),
        jitter_us: Decimal(0),
    });
    let mut config = SwitchingConfig::default();
    config.tagged_modems.insert(id("modem"));
    config.ports.insert(
        id("switch-a-p0"),
        SwitchPortConfig {
            vlan: VlanPort::Access { vid: 42 },
            ..Default::default()
        },
    );
    config.ports.insert(
        id("switch-a-p1"),
        SwitchPortConfig {
            vlan: VlanPort::Trunk {
                allowed: vec![1, 42],
                native: 1,
            },
            ..Default::default()
        },
    );
    project.switching = Some(config);
    project
}

#[test]
fn version_two_transfers_the_tag_and_replays_offline() {
    let mut local = Engine::from_project(tagged_project(false), 42, Limits::default()).unwrap();
    let mut remote = Engine::from_project(tagged_project(true), 42, Limits::default()).unwrap();
    let mut incoming = Driver::default();
    let mut outgoing = Driver::default();
    let modem = id("modem");
    incoming
        .start(
            &mut remote,
            &modem,
            ModemConfig {
                role: ModemRole::Listen,
                endpoint: "127.0.0.1:0".into(),
            },
        )
        .unwrap();
    wait(3, "version 2 listener", || {
        tick(&mut incoming, &mut remote);
        incoming.views()[&modem].state == "bridge.listening"
    });
    outgoing
        .start(
            &mut local,
            &modem,
            ModemConfig {
                role: ModemRole::Connect,
                endpoint: incoming.views()[&modem].endpoint.clone(),
            },
        )
        .unwrap();
    wait(3, "version 2 connection", || {
        tick(&mut outgoing, &mut local);
        tick(&mut incoming, &mut remote);
        outgoing.views()[&modem].state == "bridge.connected"
            && incoming.views()[&modem].state == "bridge.connected"
    });
    local
        .command(CommandEnvelope {
            api_version: 1,
            command_id: id("tagged-ping"),
            project_id: local.project().project_id.clone(),
            run_id: local.run_id().clone(),
            expected_revision: Decimal(local.revision()),
            command: Command::Ping {
                source: id("host-a"),
                destination: "192.168.1.3".into(),
                ttl: 64,
            },
        })
        .unwrap();
    wait(4, "tagged ping reply", || {
        tick(&mut outgoing, &mut local);
        tick(&mut incoming, &mut remote);
        local
            .trace()
            .iter()
            .any(|fact| fact.kind == "icmp.echo.reply")
    });
    for engine in [&local, &remote] {
        assert!(engine.trace().iter().any(|fact| fact.kind == "bridge.input"
            && fact.payload["packet"]["frame"]["vlan"] == 42
            && fact.payload["packet"]["version"] == 2
            && fact.event_schema_version == 13));
        assert!(
            engine
                .trace()
                .iter()
                .filter(|fact| fact.kind == "ethernet.received" && fact.device_id == id("host-a"))
                .all(|fact| fact.payload["frame"].get("vlan").is_none())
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
fn tagged_bridge_refuses_a_version_one_peer_before_simulated_activation() {
    let mut remote = Engine::from_project(tagged_project(true), 42, Limits::default()).unwrap();
    let mut incoming = Driver::default();
    let modem = id("modem");
    incoming
        .start(
            &mut remote,
            &modem,
            ModemConfig {
                role: ModemRole::Listen,
                endpoint: "127.0.0.1:0".into(),
            },
        )
        .unwrap();
    wait(3, "version 2 listener", || {
        tick(&mut incoming, &mut remote);
        incoming.views()[&modem].state == "bridge.listening"
    });
    let legacy = Bridge::start(ModemConfig {
        role: ModemRole::Connect,
        endpoint: incoming.views()[&modem].endpoint.clone(),
    })
    .unwrap();
    let mut rejected = false;
    wait(3, "incompatible bridge versions", || {
        tick(&mut incoming, &mut remote);
        for event in legacy.poll() {
            assert!(!matches!(event, BridgeEvent::Connected));
            rejected |= matches!(event, BridgeEvent::Disconnected(code) if code == "bridge.incompatible_version");
        }
        let state = &incoming.views()[&modem];
        rejected |= state.detail.as_deref() == Some("bridge.incompatible_version");
        rejected && state.state == "bridge.disconnected"
    });
    assert!(remote.network().bridge_session(&modem).is_none());
    assert!(
        remote
            .trace()
            .iter()
            .all(|event| event.kind != "bridge.connected")
    );
}
fn tick(d: &mut Driver, e: &mut Engine) {
    d.poll(e);
    e.pump(128, Some(e.now() + 5000)).unwrap();
    std::thread::sleep(Duration::from_millis(5));
}
#[track_caller]
fn wait(timeout: u64, description: &str, mut f: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(timeout);
    while Instant::now() < until {
        if f() {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("bridge test deadline while waiting for {description}");
}
#[test]
fn bridge_child_process() {
    let Some(dir) = std::env::var_os("SNS_BRIDGE_CHILD") else {
        return;
    };
    let dir = Path::new(&dir);
    let mut e = engine(true);
    let mut d = Driver::default();
    d.start(
        &mut e,
        &id("modem"),
        ModemConfig {
            role: ModemRole::Listen,
            endpoint: "127.0.0.1:0".into(),
        },
    )
    .unwrap();
    wait(3, "the child listener", || {
        tick(&mut d, &mut e);
        if let Some(v) = d.views().get(&id("modem"))
            && v.state == "bridge.listening"
        {
            std::fs::write(dir.join("endpoint"), &v.endpoint).unwrap();
            return true;
        }
        false
    });
    wait(8, "the parent stop signal", || {
        tick(&mut d, &mut e);
        dir.join("stop").exists()
    });
    std::fs::write(
        dir.join("remote-trace.json"),
        serde_json::to_vec_pretty(e.trace()).unwrap(),
    )
    .unwrap();
    assert!(e.trace().iter().any(|t| t.kind == "bridge.input"));
}
struct Child(std::process::Child);
impl Drop for Child {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
#[test]
fn two_real_instances_exchange_ping_record_external_inputs_and_disconnect() {
    let dir = tempfile::tempdir().unwrap();
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["bridge_child_process", "--exact", "--nocapture"])
        .env("SNS_BRIDGE_CHILD", dir.path())
        .spawn()
        .unwrap();
    let mut child = Child(child);
    wait(3, "the child endpoint file", || {
        dir.path().join("endpoint").exists()
    });
    let endpoint = std::fs::read_to_string(dir.path().join("endpoint")).unwrap();
    let mut e = engine(false);
    let mut d = Driver::default();
    d.start(
        &mut e,
        &id("modem"),
        ModemConfig {
            role: ModemRole::Connect,
            endpoint,
        },
    )
    .unwrap();
    wait(3, "the child bridge connection", || {
        tick(&mut d, &mut e);
        d.views()
            .get(&id("modem"))
            .is_some_and(|v| v.state == "bridge.connected")
    });
    let before_arrival = e.checkpoint().unwrap();
    e.command(CommandEnvelope {
        api_version: 1,
        command_id: id("ping-over-real-tunnel"),
        project_id: e.project().project_id.clone(),
        run_id: e.run_id().clone(),
        expected_revision: Decimal(0),
        command: Command::Ping {
            source: id("host-a"),
            destination: "192.168.1.3".into(),
            ttl: 64,
        },
    })
    .unwrap();
    wait(4, "the simulated ICMP reply", || {
        tick(&mut d, &mut e);
        e.trace().iter().any(|t| t.kind == "icmp.echo.reply")
    });
    assert!(
        e.trace()
            .iter()
            .any(|t| t.kind == "bridge.input" && t.payload.contains_key("packet"))
    );
    let input = e.trace().iter().find(|t| t.kind == "bridge.input").unwrap();
    let packet: BridgePacket = serde_json::from_value(input.payload["packet"].clone()).unwrap();
    // Captured external arrivals replay offline; no bridge adapter is constructed by the engine.
    assert_eq!(packet.version, 1);
    assert!(packet.budget > 0);
    let continued = before_arrival
        .replay_remaining(&e.recording().unwrap())
        .unwrap();
    assert_eq!(continued.canonical_trace(), e.canonical_trace());
    assert_eq!(
        continued.checkpoint_state().unwrap()["network"],
        e.checkpoint_state().unwrap()["network"]
    );
    let active = e.checkpoint().unwrap();
    let recovered = active.restore().unwrap();
    assert_eq!(recovered.canonical_trace(), e.canonical_trace());
    d.stop(&mut e, &id("modem"));
    assert_eq!(d.views()[&id("modem")].state, "bridge.disconnected");
    assert!(!d.active());
    std::fs::write(dir.path().join("stop"), b"stop").unwrap();
    assert!(child.0.wait().unwrap().success());
    if let Some(path) = std::env::var_os("SNS_J6_ARTIFACT_DIR") {
        let path = Path::new(&path);
        std::fs::create_dir_all(path).unwrap();
        std::fs::write(
            path.join("j6-bridge-local.json"),
            serde_json::to_vec_pretty(e.trace()).unwrap(),
        )
        .unwrap();
        std::fs::copy(
            dir.path().join("remote-trace.json"),
            path.join("j6-bridge-remote.json"),
        )
        .unwrap();
    }
    let offline = e.recording().unwrap().replay().unwrap();
    assert_eq!(offline.canonical_trace(), e.canonical_trace());
    assert_eq!(
        offline.checkpoint_state().unwrap(),
        e.checkpoint_state().unwrap()
    );
    let before = e
        .trace()
        .iter()
        .filter(|t| t.kind == "bridge.input")
        .count();
    for _ in 0..10 {
        tick(&mut d, &mut e);
    }
    assert_eq!(
        e.trace()
            .iter()
            .filter(|t| t.kind == "bridge.input")
            .count(),
        before
    );
}
fn listening() -> (Bridge, String) {
    let b = Bridge::start(ModemConfig {
        role: ModemRole::Listen,
        endpoint: "127.0.0.1:0".into(),
    })
    .unwrap();
    let mut endpoint = None;
    wait(2, "the modem listener", || {
        for e in b.poll() {
            if let BridgeEvent::Listening(a) = e {
                endpoint = Some(a.to_string());
            }
        }
        endpoint.is_some()
    });
    (b, endpoint.unwrap())
}

fn expect_disconnect(bridge: &Bridge, expected: &str) {
    wait(2, expected, || {
        for event in bridge.poll() {
            match event {
                BridgeEvent::Packet(_) => panic!("received a packet while waiting for {expected}"),
                BridgeEvent::Disconnected(code) => {
                    assert_eq!(code, expected);
                    return true;
                }
                _ => {}
            }
        }
        false
    });
}

fn check_raw_peer(expected: &str, send: impl FnOnce(&mut TcpStream)) {
    const GREETING: &[u8] = b"SNS-BRIDGE/1\n";
    let (bridge, endpoint) = listening();
    let mut peer = TcpStream::connect(endpoint).unwrap();
    peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let mut received = [0; GREETING.len()];
    peer.read_exact(&mut received).expect("read modem greeting");
    assert_eq!(&received, GREETING);
    // Keep the socket open while the modem examines the bytes. Closing with
    // unread data can reset the stream before the protocol check runs.
    send(&mut peer);
    expect_disconnect(&bridge, expected);
}

#[test]
fn absent_endpoint_bad_version_oversize_and_mid_frame_cut_have_explicit_states() {
    // Reserve then close a local port, making refusal deterministic on the test host.
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = l.local_addr().unwrap();
    drop(l);
    let b = Bridge::start(ModemConfig {
        role: ModemRole::Connect,
        endpoint: address.to_string(),
    })
    .unwrap();
    expect_disconnect(&b, "bridge.endpoint_unavailable");

    check_raw_peer("bridge.incompatible_version", |peer| {
        peer.write_all(b"SNS-BRIDGE/2\n").unwrap();
    });
    check_raw_peer("bridge.message_too_large", |peer| {
        peer.write_all(b"SNS-BRIDGE/1\n").unwrap();
        peer.write_all(&((BRIDGE_MAX_PACKET + 1) as u32).to_be_bytes())
            .unwrap();
    });
    check_raw_peer("bridge.disconnected", |peer| {
        peer.write_all(b"SNS-BRIDGE/1\n").unwrap();
        peer.write_all(&1000u32.to_be_bytes()).unwrap();
        peer.write_all(b"{\"version\":1").unwrap();
        peer.shutdown(Shutdown::Write).unwrap();
    });
}
