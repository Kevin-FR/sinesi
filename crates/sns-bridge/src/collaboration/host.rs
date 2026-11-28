use super::{
    Action, Code, Connection, Failure, Frame, Profile, SessionEvent, notify, private_address,
};
use sns_collab::{
    Decision, Envelope, Host, MAX_CLASSROOM_PARTICIPANTS, MAX_PARTICIPANTS, Message,
    QUEUE_CAPACITY, SubmissionReceipt, VERSION,
};
use sns_model::Id;
use std::{
    collections::BTreeMap,
    io::ErrorKind,
    net::{IpAddr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

enum Outgoing {
    Frame(Frame),
    Message(Message),
}

enum Incoming {
    Join(sns_collab::Join, bool),
    Action(Action),
}

struct Peer {
    remote: IpAddr,
    actor: Option<Id>,
    output: mpsc::SyncSender<Outgoing>,
    exit: Arc<Mutex<Option<Failure>>>,
}

impl Peer {
    fn send(&self, data: Outgoing) -> Result<(), Failure> {
        self.output.try_send(data).map_err(|_| "collab.queue_full")
    }
}

struct Controller<'a> {
    host: Host,
    code: Code,
    peers: BTreeMap<u64, Peer>,
    failures: BTreeMap<IpAddr, (u8, Instant)>,
    input: mpsc::SyncSender<(u64, Incoming)>,
    events: &'a mpsc::SyncSender<SessionEvent>,
    started: Instant,
    next_peer: u64,
}

pub(super) fn serve(
    endpoint: SocketAddr,
    host: Host,
    protected: bool,
    actions: mpsc::Receiver<Action>,
    events: &mpsc::SyncSender<SessionEvent>,
    stop: &AtomicBool,
) -> Result<(), Failure> {
    let listener = TcpListener::bind(endpoint).map_err(|_| "collab.endpoint_unavailable")?;
    listener
        .set_nonblocking(true)
        .map_err(|_| "collab.io_error")?;
    let code = Code::generate(protected)?;
    let endpoint = listener.local_addr().map_err(|_| "collab.io_error")?;
    let initial = Arc::new(host.snapshot().map_err(|_| "collab.invalid_message")?);
    notify(
        events,
        SessionEvent::Listening {
            endpoint,
            code: code.clone(),
        },
    )?;
    notify(events, SessionEvent::Joined(host.owner().clone()))?;
    notify(events, SessionEvent::Snapshot(initial))?;
    let (input, requests) = mpsc::sync_channel(QUEUE_CAPACITY);
    let mut controller = Controller {
        host,
        code,
        peers: BTreeMap::new(),
        failures: BTreeMap::new(),
        input,
        events,
        started: Instant::now(),
        next_peer: 0,
    };
    controller.presence()?;
    while !stop.load(Ordering::Relaxed) {
        controller.reap()?;
        for _ in 0..QUEUE_CAPACITY {
            match requests.try_recv() {
                Ok((peer, Incoming::Join(join, observer))) => {
                    controller.join(peer, join, observer)?
                }
                Ok((peer, Incoming::Action(action))) => {
                    if let Some(author) = controller.peers.get(&peer).and_then(|p| p.actor.clone())
                    {
                        controller.action(Some(peer), &author, action)?;
                    }
                }
                Err(_) => break,
            }
        }
        for _ in 0..QUEUE_CAPACITY {
            match actions.try_recv() {
                Ok(action) => controller.action(None, &controller.host.owner().clone(), action)?,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
            }
        }
        let now_ms = controller.now_ms();
        for lease in controller.host.expire(now_ms) {
            controller.lease(lease)?;
        }
        match listener.accept() {
            Ok((stream, remote)) => controller.accept(stream, remote),
            Err(error) if error.kind() == ErrorKind::WouldBlock => {}
            Err(_) => return Err("collab.io_error"),
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    for peer in controller.peers.values() {
        let _ = peer.send(Outgoing::Frame(Frame::Bye("collab.closed".into())));
    }
    Ok(())
}

impl Controller<'_> {
    fn now_ms(&self) -> u64 {
        self.started
            .elapsed()
            .as_millis()
            .try_into()
            .unwrap_or(u64::MAX)
    }

    fn accept(&mut self, stream: TcpStream, remote: SocketAddr) {
        let now = Instant::now();
        let ip = remote.ip();
        self.failures.retain(|_, (_, end)| *end > now);
        let already_authenticating = self
            .peers
            .values()
            .any(|p| p.remote == ip && p.actor.is_none());
        let capacity = if self.code.is_protected() {
            MAX_CLASSROOM_PARTICIPANTS
        } else {
            MAX_PARTICIPANTS
        };
        let failure = if !private_address(ip) {
            Some("collab.address_not_private")
        } else if self
            .failures
            .get(&ip)
            .is_some_and(|(attempts, _)| *attempts >= 3)
        {
            Some("collab.auth_locked")
        } else if self.peers.len() >= capacity - 1 {
            Some("collab.session_full")
        } else if already_authenticating {
            Some("collab.auth_timeout")
        } else {
            None
        };
        let denied = |stream: TcpStream, reason: Failure| {
            // Admission failures send one short frame without occupying a peer slot.
            let _ = stream.set_nonblocking(true);
            let Ok(mut connection) = Connection::new(stream) else {
                return;
            };
            let _ = connection.send(&Frame::Bye(reason.into()));
        };
        if let Some(reason) = failure {
            denied(stream, reason);
            return;
        }
        self.next_peer += 1;
        let number = self.next_peer;
        let (output, outgoing) = mpsc::sync_channel(QUEUE_CAPACITY);
        let exit = Arc::new(Mutex::new(None));
        let exit_worker = exit.clone();
        let input = self.input.clone();
        let code = self.code.clone();
        let profile = Profile::from(self.host.editor().project());
        if std::thread::Builder::new()
            .name("sinesi-collab-peer".into())
            .spawn(move || {
                let failure = peer_loop(stream, number, &code, profile, &input, outgoing)
                    .err()
                    .unwrap_or("collab.closed");
                *exit_worker.lock().expect("peer exit status") = Some(failure);
            })
            .is_ok()
        {
            self.peers.insert(
                number,
                Peer {
                    remote: ip,
                    actor: None,
                    output,
                    exit,
                },
            );
        }
    }

    fn reap(&mut self) -> Result<(), Failure> {
        let mut closed = Vec::new();
        for (&number, peer) in &self.peers {
            if let Some(reason) = *peer.exit.lock().expect("peer exit status") {
                closed.push((number, reason));
            }
        }
        for (number, reason) in closed {
            if let Some(peer) = self.peers.get(&number)
                && peer.actor.is_none()
                && matches!(
                    reason,
                    "collab.auth_failed" | "collab.auth_timeout" | "collab.host_lost"
                )
            {
                let now = Instant::now();
                if self.failures.len() < 256 || self.failures.contains_key(&peer.remote) {
                    let (attempts, end) = self.failures.entry(peer.remote).or_insert((0, now));
                    if *end <= now {
                        *attempts = 0;
                    }
                    *attempts = attempts.saturating_add(1);
                    *end = now + Duration::from_secs(30);
                }
            }
            self.remove(number)?;
        }
        Ok(())
    }

    fn remove(&mut self, number: u64) -> Result<(), Failure> {
        let Some(peer) = self.peers.remove(&number) else {
            return Ok(());
        };
        if let Some(actor) = peer.actor {
            for lease in self.host.leave(&actor) {
                self.lease(lease)?;
            }
            self.presence()?;
        }
        Ok(())
    }

    fn join(&mut self, number: u64, join: sns_collab::Join, observer: bool) -> Result<(), Failure> {
        let Some(peer) = self.peers.get_mut(&number) else {
            return Ok(());
        };
        let admission = if observer {
            self.host.follow(VERSION, join)
        } else {
            self.host.join(VERSION, join)
        };
        let actor = match admission {
            Ok(actor) => actor,
            Err(rejected) => {
                let _ = peer.send(Outgoing::Frame(Frame::Bye(rejected.code)));
                return self.remove(number);
            }
        };
        self.failures.remove(&peer.remote);
        peer.actor = Some(actor.clone());
        self.send_to(number, Outgoing::Frame(Frame::Joined(actor)))?;
        self.snapshot(Some(number))?;
        self.presence()?;
        for lease in self.host.lease_states(self.now_ms()) {
            self.send_to(number, Outgoing::Message(Message::LeaseState(lease)))?;
        }
        Ok(())
    }

    fn send_to(&mut self, number: u64, msg: Outgoing) -> Result<(), Failure> {
        if self
            .peers
            .get(&number)
            .is_some_and(|peer| peer.send(msg).is_err())
        {
            self.remove(number)?;
        }
        Ok(())
    }

    fn broadcast(&mut self, mut make: impl FnMut() -> Outgoing) -> Result<(), Failure> {
        let full = self
            .peers
            .iter()
            .filter(|(_, peer)| peer.actor.is_some() && peer.send(make()).is_err())
            .map(|(number, _)| *number)
            .collect::<Vec<_>>();
        for number in full {
            self.remove(number)?;
        }
        Ok(())
    }

    fn presence(&mut self) -> Result<(), Failure> {
        let participants = self.host.participants().clone();
        notify(
            self.events,
            SessionEvent::Participants(participants.clone()),
        )?;
        self.broadcast(|| Outgoing::Frame(Frame::Presence(participants.clone())))
    }

    fn lease(&mut self, state: sns_collab::LeaseState) -> Result<(), Failure> {
        notify(self.events, SessionEvent::Lease(state.clone()))?;
        self.broadcast(|| Outgoing::Message(Message::LeaseState(state.clone())))
    }

    fn snapshot(&mut self, peer: Option<u64>) -> Result<(), Failure> {
        let snapshot = self.host.snapshot().map_err(|_| "collab.invalid_message")?;
        if let Some(number) = peer {
            self.send_to(
                number,
                Outgoing::Message(Message::Snapshot(Box::new(snapshot))),
            )?;
            if let Some(projection) = self.host.projection().cloned() {
                self.send_to(number, Outgoing::Message(Message::Projection(projection)))?;
            }
            return Ok(());
        }
        notify(
            self.events,
            SessionEvent::Snapshot(Arc::new(snapshot.clone())),
        )?;
        self.broadcast(|| Outgoing::Message(Message::Snapshot(Box::new(snapshot.clone()))))
    }

    fn rejected(
        &mut self,
        peer: Option<u64>,
        rejected: &sns_collab::Rejected,
    ) -> Result<(), Failure> {
        if let Some(number) = peer {
            self.send_to(
                number,
                Outgoing::Message(Message::Rejected(rejected.clone())),
            )
        } else {
            notify(
                self.events,
                SessionEvent::Rejected(Arc::new(rejected.clone())),
            )
        }
    }

    fn action(&mut self, peer: Option<u64>, author: &Id, action: Action) -> Result<(), Failure> {
        let now = self.now_ms();
        match action {
            Action::Submit(request) => {
                let revision = self.host.editor().revision();
                let lease_before = self.host.lease_states(now);
                let (receipt, repeat) = self.host.submit(author, request, now);
                let Decision::Accepted(accepted) = receipt else {
                    let Decision::Rejected(rejected) = receipt else {
                        unreachable!()
                    };
                    return self.rejected(peer, &rejected);
                };
                if repeat || accepted.revision.0 == revision {
                    if let Some(number) = peer {
                        return self.send_to(
                            number,
                            Outgoing::Message(Message::Accepted(Box::new((*accepted).clone()))),
                        );
                    }
                    return notify(self.events, SessionEvent::Accepted(accepted));
                }
                // Late joiners do not have the undo stack. Send the resulting snapshot
                // first, so the receipt acknowledges a revision already visible.
                if accepted.request.intent.requires_history_snapshot() {
                    self.snapshot(None)?;
                }
                notify(self.events, SessionEvent::Accepted(accepted.clone()))?;
                self.broadcast(|| {
                    Outgoing::Message(Message::Accepted(Box::new((*accepted).clone())))
                })?;
                for lease in self.host.lease_states(now) {
                    if !lease_before.contains(&lease) {
                        self.lease(lease)?;
                    }
                }
            }
            Action::Lease(request) => match self.host.lease(author, request, now) {
                Ok(state) => self.lease(state)?,
                Err(rejected) => self.rejected(peer, &rejected)?,
            },
            Action::Snapshot => self.snapshot(peer)?,
            Action::Publish(projection) if peer.is_none() => {
                match self.host.publish(author, projection.clone()) {
                    Ok(()) => {
                        notify(self.events, SessionEvent::Projection(projection.clone()))?;
                        self.broadcast(|| {
                            Outgoing::Message(Message::Projection(projection.clone()))
                        })?;
                    }
                    Err(error) => notify(self.events, SessionEvent::ClassroomError(error.code))?,
                }
            }
            Action::HandIn(report) => {
                let Some(number) = peer else {
                    return Err("collab.invalid_message");
                };
                let result = self.host.submit_report(author, &report);
                let receipt = SubmissionReceipt {
                    id: report.id.clone(),
                    error: result.as_ref().err().map(|code| (*code).into()),
                };
                if result == Ok(true) {
                    let pseudonym = self.host.participants()[author].clone();
                    notify(
                        self.events,
                        SessionEvent::ReportReceived { pseudonym, report },
                    )?;
                }
                self.send_to(number, Outgoing::Message(Message::ReportReceipt(receipt)))?;
            }
            Action::Exclude(actor) if peer.is_none() => {
                if let Some(number) = self
                    .peers
                    .iter()
                    .find(|(_, peer)| peer.actor.as_ref() == Some(&actor))
                    .map(|(number, _)| *number)
                {
                    self.send_to(
                        number,
                        Outgoing::Frame(Frame::Bye("collab.excluded".into())),
                    )?;
                    self.remove(number)?;
                }
            }
            Action::Exclude(_) | Action::Publish(_) => return Err("collab.invalid_message"),
        }
        Ok(())
    }
}

fn peer_loop(
    stream: TcpStream,
    number: u64,
    code: &Code,
    profile: Profile,
    input: &mpsc::SyncSender<(u64, Incoming)>,
    outgoing: mpsc::Receiver<Outgoing>,
) -> Result<(), Failure> {
    // Winsock can inherit the listener's nonblocking mode. Peer I/O relies on
    // the connection's read and write timeouts, including during snapshots.
    stream
        .set_nonblocking(false)
        .map_err(|_| "collab.io_error")?;
    let mut connection = Connection::new(stream)?;
    connection.server_authenticate(code)?;
    let version = connection.version();
    connection.send(&Frame::Ready(profile))?;
    let (join, observer) = connection.await_join()?;
    input
        .try_send((number, Incoming::Join(join, observer)))
        .map_err(|_| "collab.queue_full")?;
    loop {
        for _ in 0..8 {
            match outgoing.try_recv() {
                Ok(Outgoing::Frame(Frame::Bye(reason))) => {
                    connection.send(&Frame::Bye(reason))?;
                    return Ok(());
                }
                Ok(Outgoing::Frame(frame)) => connection.send(&frame)?,
                Ok(Outgoing::Message(message)) => connection.send_message(message)?,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
            }
        }
        let Some(frame) = connection.receive(false)? else {
            continue;
        };
        let action = match frame {
            Frame::Packet(Envelope {
                protocol_version,
                message,
            }) if protocol_version == version => match message {
                Message::Intent(sns_collab::Request {
                    intent: sns_collab::Intent::UndoSelection { .. },
                    ..
                }) if version != VERSION => return Err("collab.protection_required"),
                Message::Intent(request) => Action::Submit(request),
                Message::LeaseRequest(lease) => Action::Lease(lease),
                Message::Report(report) if version == VERSION => Action::HandIn(report),
                _ => return Err("collab.invalid_message"),
            },
            Frame::SnapshotRequest => Action::Snapshot,
            Frame::Bye(_) => return Ok(()),
            _ => return Err("collab.incompatible_version"),
        };
        input
            .try_send((number, Incoming::Action(action)))
            .map_err(|_| "collab.queue_full")?;
    }
}
