//! Explicit native collaboration transport. All socket operations stay on workers.
mod connection;
mod host;
mod secure;

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use connection::{Connection, Frame, random};
use serde::{Deserialize, Serialize};
use sns_collab::{
    Envelope, Join, LeaseRequest, LeaseState, MAX_CLASSROOM_PARTICIPANTS, Message,
    MissionSubmission, Projection, QUEUE_CAPACITY, Rejected, Request, Snapshot, SubmissionReceipt,
};
use sns_model::{Diagnostic, Id, Project};
use std::{
    collections::BTreeMap,
    net::{IpAddr, SocketAddr},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

type Failure = &'static str;
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const CLASSROOM_PREFIX: &str = "SNS2-";

#[derive(Clone)]
pub struct Code {
    invitation: String,
    secret: Option<[u8; 32]>,
}

impl Code {
    pub fn parse(text: &str) -> Result<Self, Diagnostic> {
        let text = text.trim();
        if let Some(encoded) = text.strip_prefix(CLASSROOM_PREFIX) {
            if encoded.len() != 43 {
                return Err(diagnostic("collab.invalid_code"));
            }
            let secret = URL_SAFE_NO_PAD
                .decode(encoded)
                .ok()
                .and_then(|bytes| bytes.try_into().ok())
                .ok_or_else(|| diagnostic("collab.invalid_code"))?;
            return Ok(Self {
                invitation: text.to_owned(),
                secret: Some(secret),
            });
        }
        let code = text.to_ascii_uppercase();
        if code.len() != 8 || !code.bytes().all(|b| ALPHABET.contains(&b)) {
            return Err(diagnostic("collab.invalid_code"));
        }
        Ok(Self {
            invitation: code,
            secret: None,
        })
    }

    fn generate(protected: bool) -> Result<Self, Failure> {
        if protected {
            let secret: [u8; 32] = random()?;
            return Ok(Self {
                invitation: format!("{CLASSROOM_PREFIX}{}", URL_SAFE_NO_PAD.encode(secret)),
                secret: Some(secret),
            });
        }
        Ok(Self {
            invitation: random::<8>()?
                .into_iter()
                .map(|byte| char::from(ALPHABET[(byte & 31) as usize]))
                .collect(),
            secret: None,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.invitation
    }

    pub fn is_protected(&self) -> bool {
        self.secret.is_some()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub schema_version: u32,
    pub semantic_profile: String,
}

impl From<&Project> for Profile {
    fn from(project: &Project) -> Self {
        Self {
            schema_version: project.schema_version,
            semantic_profile: project.semantic_profile.clone(),
        }
    }
}

pub struct JoinSession {
    pub endpoint: SocketAddr,
    pub code: Code,
    pub pseudonym: String,
    /// Set by a caller that requires an exact project profile.
    pub expected_profile: Option<Profile>,
}

#[derive(Clone)]
pub enum SessionEvent {
    Listening {
        endpoint: SocketAddr,
        code: Code,
    },
    Joined(Id),
    Participants(BTreeMap<Id, String>),
    Snapshot(Arc<Snapshot>),
    Accepted(Arc<sns_collab::Accepted>),
    Rejected(Arc<Rejected>),
    Lease(LeaseState),
    Projection(Projection),
    ReportReceived {
        pseudonym: String,
        report: MissionSubmission,
    },
    ReportReceipt(SubmissionReceipt),
    ClassroomError(String),
    Closed(Failure),
}

pub enum Action {
    Submit(Request),
    Lease(LeaseRequest),
    Snapshot,
    Exclude(Id),
    Publish(Projection),
    HandIn(MissionSubmission),
}

pub struct Session {
    actions: mpsc::SyncSender<Action>,
    events: mpsc::Receiver<SessionEvent>,
    stop: Arc<AtomicBool>,
    terminated: bool,
    protected: bool,
    host_authority: bool,
}

impl Session {
    pub fn host(endpoint: SocketAddr, host: sns_collab::Host) -> Result<Self, Diagnostic> {
        Self::host_with_protection(endpoint, false, move || Ok(host))
    }

    pub fn host_classroom(
        endpoint: SocketAddr,
        host: sns_collab::Host,
    ) -> Result<Self, Diagnostic> {
        Self::host_with_protection(endpoint, true, move || Ok(host))
    }

    pub fn host_project(
        endpoint: SocketAddr,
        project: Project,
        revision: u64,
        serial: u64,
        pseudonym: String,
        protected: bool,
    ) -> Result<Self, Diagnostic> {
        Self::host_with_protection(endpoint, protected, move || {
            sns_collab::Host::from_project(project, revision, serial, pseudonym)
        })
    }

    fn host_with_protection(
        endpoint: SocketAddr,
        protected: bool,
        prepare: impl FnOnce() -> Result<sns_collab::Host, Diagnostic> + Send + 'static,
    ) -> Result<Self, Diagnostic> {
        if !private_address(endpoint.ip()) {
            return Err(diagnostic("collab.address_not_private"));
        }
        Self::start(
            "sinesi-collab-host",
            protected,
            true,
            move |actions, events, stop| {
                let host = prepare().map_err(|_| "collab.invalid_message")?;
                host::serve(endpoint, host, protected, actions, events, stop)
            },
        )
    }

    pub fn join(options: JoinSession) -> Result<Self, Diagnostic> {
        Self::connect(options, false)
    }

    pub fn follow(options: JoinSession) -> Result<Self, Diagnostic> {
        Self::connect(options, true)
    }

    fn connect(options: JoinSession, observer: bool) -> Result<Self, Diagnostic> {
        if observer && !options.code.is_protected() {
            return Err(diagnostic("collab.protection_required"));
        }
        if !private_address(options.endpoint.ip()) {
            return Err(diagnostic("collab.address_not_private"));
        }
        Self::start(
            "sinesi-collab-client",
            options.code.is_protected(),
            false,
            move |actions, events, stop| receive(options, observer, actions, events, stop),
        )
    }

    fn start(
        name: &str,
        protected: bool,
        host_authority: bool,
        worker: impl FnOnce(
            mpsc::Receiver<Action>,
            &mpsc::SyncSender<SessionEvent>,
            &AtomicBool,
        ) -> Result<(), Failure>
        + Send
        + 'static,
    ) -> Result<Self, Diagnostic> {
        let (actions, requests) = mpsc::sync_channel(QUEUE_CAPACITY);
        let (send, events) = mpsc::sync_channel(QUEUE_CAPACITY);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_worker = stop.clone();
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let failure = worker(requests, &send, &stop_worker)
                    .err()
                    .unwrap_or("collab.closed");
                let _ = send.try_send(SessionEvent::Closed(failure));
            })
            .map_err(|_| diagnostic("collab.worker_failed"))?;
        Ok(Self {
            actions,
            events,
            stop,
            terminated: false,
            protected,
            host_authority,
        })
    }

    pub fn send(&self, action: Action) -> Result<(), Diagnostic> {
        if !self.protected
            && matches!(
                &action,
                Action::Publish(_)
                    | Action::HandIn(_)
                    | Action::Submit(Request {
                        intent: sns_collab::Intent::UndoSelection { .. },
                        ..
                    })
            )
        {
            return Err(diagnostic("collab.protection_required"));
        }
        if matches!(&action, Action::Publish(_)) && !self.host_authority {
            return Err(diagnostic("collab.projection_refused"));
        }
        if matches!(&action, Action::HandIn(_)) && self.host_authority {
            return Err(diagnostic("collab.not_joined"));
        }
        if let Action::Submit(ref request) = action {
            let envelope = Envelope::new(Message::Intent(request.clone()));
            envelope.encode(sns_collab::MAX_FRAME_BYTES - 128)?;
        }
        self.actions.try_send(action).map_err(|error| {
            diagnostic(match error {
                mpsc::TrySendError::Full(_) => "collab.queue_full",
                mpsc::TrySendError::Disconnected(_) => "collab.host_lost",
            })
        })
    }

    pub fn poll(&mut self) -> Vec<SessionEvent> {
        let mut result = Vec::new();
        for _ in 0..QUEUE_CAPACITY {
            match self.events.try_recv() {
                Ok(event) => {
                    if matches!(event, SessionEvent::Closed(_)) {
                        self.terminated = true;
                    }
                    result.push(event);
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    if !self.terminated {
                        self.terminated = true;
                        result.push(SessionEvent::Closed("collab.queue_full"));
                    }
                    break;
                }
            }
        }
        result
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn receive(
    options: JoinSession,
    observer: bool,
    actions: mpsc::Receiver<Action>,
    events: &mpsc::SyncSender<SessionEvent>,
    stop: &AtomicBool,
) -> Result<(), Failure> {
    let mut connection = Connection::connect(options.endpoint)?;
    let profile = connection.client_authenticate(&options.code)?;
    let version = connection.version();
    let expected = options.expected_profile.unwrap_or(profile);
    let join = Join {
        project_schema_version: expected.schema_version,
        semantic_profile: expected.semantic_profile,
        pseudonym: options.pseudonym,
    };
    connection.send_message(if observer {
        Message::Follow(join)
    } else {
        Message::Join(join)
    })?;
    while !stop.load(Ordering::Relaxed) {
        for _ in 0..QUEUE_CAPACITY {
            match actions.try_recv() {
                Ok(Action::Submit(request)) => connection.send_message(Message::Intent(request))?,
                Ok(Action::Lease(lease)) => {
                    connection.send_message(Message::LeaseRequest(lease))?
                }
                Ok(Action::Snapshot) => connection.send(&Frame::SnapshotRequest)?,
                Ok(Action::HandIn(report)) => connection.send_message(Message::Report(report))?,
                Ok(Action::Exclude(_) | Action::Publish(_)) => {
                    return Err("collab.invalid_message");
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
            }
        }
        let Some(frame) = connection.receive(true)? else {
            continue;
        };
        let item = match frame {
            Frame::Joined(actor) => SessionEvent::Joined(actor),
            Frame::Presence(participants) if participants.len() <= MAX_CLASSROOM_PARTICIPANTS => {
                SessionEvent::Participants(participants)
            }
            Frame::Packet(Envelope {
                protocol_version,
                message,
            }) if protocol_version == version => match message {
                Message::Snapshot(snapshot) => SessionEvent::Snapshot(Arc::from(snapshot)),
                Message::Accepted(accepted) => SessionEvent::Accepted(Arc::from(accepted)),
                Message::Rejected(rejected) => SessionEvent::Rejected(Arc::new(rejected)),
                Message::LeaseState(lease) => SessionEvent::Lease(lease),
                Message::Projection(projection) => SessionEvent::Projection(projection),
                Message::ReportReceipt(receipt) => SessionEvent::ReportReceipt(receipt),
                _ => return Err("collab.invalid_message"),
            },
            Frame::Bye(reason) => return Err(remote_failure(&reason)),
            _ => return Err("collab.incompatible_version"),
        };
        notify(events, item)?;
    }
    Ok(())
}

fn diagnostic(code: Failure) -> Diagnostic {
    Diagnostic::new(code, "session")
}

fn notify(events: &mpsc::SyncSender<SessionEvent>, event: SessionEvent) -> Result<(), Failure> {
    events.try_send(event).map_err(|_| "collab.queue_full")
}

fn private_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(ip) => ip.is_private() || ip.is_link_local() || ip.is_loopback(),
        IpAddr::V6(ip) => ip.to_ipv4_mapped().map_or_else(
            || ip.is_unique_local() || ip.is_unicast_link_local() || ip.is_loopback(),
            |ip| private_address(IpAddr::V4(ip)),
        ),
    }
}

fn remote_failure(reason: &str) -> Failure {
    match reason {
        "collab.auth_failed" => "collab.auth_failed",
        "collab.auth_timeout" => "collab.auth_timeout",
        "collab.auth_locked" => "collab.auth_locked",
        "collab.incompatible_version" => "collab.incompatible_version",
        "collab.invalid_message" => "collab.invalid_message",
        "collab.protection_required" => "collab.protection_required",
        "collab.queue_full" => "collab.queue_full",
        "collab.session_full" => "collab.session_full",
        "collab.excluded" => "collab.excluded",
        "collab.closed" => "collab.closed",
        _ => "collab.host_lost",
    }
}

#[cfg(test)]
mod bounded_tests {
    use super::*;

    #[test]
    fn controller_queue_reports_saturation_without_discarding_existing_actions() {
        let (actions, receiver) = mpsc::sync_channel(QUEUE_CAPACITY);
        let (_, events) = mpsc::sync_channel(QUEUE_CAPACITY);
        let session = Session {
            actions,
            events,
            stop: Arc::new(AtomicBool::new(false)),
            terminated: false,
            protected: false,
            host_authority: false,
        };
        for _ in 0..QUEUE_CAPACITY {
            session.send(Action::Snapshot).unwrap();
        }
        assert_eq!(
            session.send(Action::Snapshot).unwrap_err().code,
            "collab.queue_full"
        );
        assert!(matches!(receiver.try_recv().unwrap(), Action::Snapshot));
        session.send(Action::Snapshot).unwrap();
        assert_eq!(receiver.try_iter().count(), QUEUE_CAPACITY);
    }
}
