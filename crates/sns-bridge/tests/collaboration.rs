#![cfg(not(target_arch = "wasm32"))]
use base64::{Engine, engine::general_purpose::STANDARD};
use sns_bridge::collaboration::{Action, Code, JoinSession, Profile, Session, SessionEvent};
use sns_collab::{Host, Intent, Replica, Request, project_digest};
use sns_model::{Decimal, DeviceKind, Id, MAX_BODY_BYTES, MAX_PROJECT_DOCUMENT_BYTES, VirtualFile};
use sns_topology::Editor;
use std::{
    net::SocketAddr,
    time::{Duration, Instant},
};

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
    let mut host = Session::host(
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
    let (_host, endpoint, code) = start(Editor::new(project).unwrap());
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
