mod classroom_ui;

use super::*;
use sns_bridge::collaboration::{Action, Code, JoinSession, Session, SessionEvent};
use sns_collab::{
    Intent, LeaseAction, LeaseRequest, LeaseState, MAX_OBSERVED_EVENTS, MissionSubmission,
    ObservedEvent, Projection, QUEUE_CAPACITY, Rejected, Replica, Request, SimulationObservation,
    Snapshot,
};
use std::{
    collections::{BTreeMap, VecDeque},
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Host,
    Participant,
    Observer,
}

enum StartSession {
    Team,
    Classroom,
    Join,
    Follow,
}

#[derive(Default)]
pub(super) struct CollaborationUi {
    pub(super) available: bool,
    open: bool,
    role: Option<Role>,
    protected: bool,
    session: Option<Session>,
    actor: Option<Id>,
    participants: BTreeMap<Id, String>,
    leases: BTreeMap<Id, LeaseState>,
    requested_device: Option<Id>,
    queued: VecDeque<SessionEvent>,
    needs_snapshot: bool,
    resync_requested: bool,
    ready: bool,
    offline: bool,
    serial: u64,
    pending: Option<Request>,
    rejection: Option<Arc<Rejected>>,
    problem: Option<String>,
    endpoint: String,
    code: String,
    pseudonym: String,
    listening: Option<(SocketAddr, Code)>,
    broadcast: bool,
    published: Option<(u64, Projection)>,
    sent_at: Option<Instant>,
    projection: Option<Projection>,
    mission_to_submit: Option<sns_missions::Report>,
    report_pending: Option<Id>,
    report_delivered: bool,
    reports: Vec<(String, MissionSubmission)>,
    recent_moves: VecDeque<u64>,
}

impl CollaborationUi {
    fn reset(&mut self) {
        *self = Self {
            available: self.available,
            open: self.open,
            endpoint: std::mem::take(&mut self.endpoint),
            pseudonym: std::mem::take(&mut self.pseudonym),
            ..Self::default()
        };
    }

    fn send(&self, action: Action) -> Result<(), Diagnostic> {
        self.session
            .as_ref()
            .ok_or_else(|| Diagnostic::new("collab.host_lost", "session"))?
            .send(action)
    }

    fn is_participant(&self) -> bool {
        matches!(self.role, Some(Role::Participant | Role::Observer))
    }

    pub(super) fn is_observer(&self) -> bool {
        self.role == Some(Role::Observer)
    }

    pub(super) fn shared(&self) -> bool {
        self.role.is_some()
    }

    pub(super) fn copy_required(&self) -> bool {
        self.is_participant()
    }

    pub(super) fn finish_copy(&mut self) {
        if self.offline && self.is_participant() {
            self.reset();
        }
    }

    fn lease_request(&mut self, target: Option<Id>) {
        if self.is_observer()
            || !self.ready
            || self.session.is_none()
            || self.requested_device == target
        {
            return;
        }
        if let Some(device) = self.requested_device.take() {
            let _ = self.send(Action::Lease(LeaseRequest {
                device,
                action: LeaseAction::Release,
            }));
        }
        if let Some(device) = &target {
            let _ = self.send(Action::Lease(LeaseRequest {
                device: device.clone(),
                action: LeaseAction::Acquire,
            }));
        }
        self.requested_device = target;
    }

    fn submit(&mut self, revision: u64, intent: Intent) -> Result<(), Diagnostic> {
        if self.is_observer() {
            return Err(Diagnostic::new("collab.observer_read_only", "session"));
        }
        if self.offline || !self.ready || self.needs_snapshot || self.pending.is_some() {
            return Err(Diagnostic::new(
                if self.offline {
                    "collab.save_copy_first"
                } else {
                    "collab.waiting"
                },
                "session",
            ));
        }
        self.serial += 1;
        let request = Request {
            command_id: Id::new(format!("edit-{}", self.serial))?,
            base_revision: Decimal(revision),
            intent,
        };
        self.send(Action::Submit(request.clone()))?;
        self.pending = Some(request);
        self.rejection = None;
        self.problem = None;
        Ok(())
    }
}

impl Workbench {
    pub fn enable_local_collaboration(&mut self) {
        self.collaboration.available = true;
    }

    pub fn host_collaboration(
        &mut self,
        endpoint: SocketAddr,
        pseudonym: String,
    ) -> Result<(), Diagnostic> {
        self.host_collaboration_with_protection(endpoint, pseudonym, false)
    }

    pub fn host_classroom(
        &mut self,
        endpoint: SocketAddr,
        pseudonym: String,
    ) -> Result<(), Diagnostic> {
        self.host_collaboration_with_protection(endpoint, pseudonym, true)
    }

    fn host_collaboration_with_protection(
        &mut self,
        endpoint: SocketAddr,
        pseudonym: String,
        protected: bool,
    ) -> Result<(), Diagnostic> {
        self.collaboration_start_allowed()?;
        let session = Session::host_project(
            endpoint,
            self.project().clone(),
            self.editor.revision(),
            self.editor.identity_serial(),
            pseudonym,
            protected,
        )?;
        self.collaboration.reset();
        self.collaboration.available = true;
        self.collaboration.role = Some(Role::Host);
        self.collaboration.protected = protected;
        self.collaboration.session = Some(session);
        Ok(())
    }

    pub fn join_collaboration(
        &mut self,
        endpoint: SocketAddr,
        code: Code,
        pseudonym: String,
    ) -> Result<(), Diagnostic> {
        self.connect_collaboration(endpoint, code, pseudonym, Role::Participant)
    }

    pub fn follow_collaboration(
        &mut self,
        endpoint: SocketAddr,
        code: Code,
        pseudonym: String,
    ) -> Result<(), Diagnostic> {
        self.connect_collaboration(endpoint, code, pseudonym, Role::Observer)
    }

    fn connect_collaboration(
        &mut self,
        endpoint: SocketAddr,
        code: Code,
        pseudonym: String,
        role: Role,
    ) -> Result<(), Diagnostic> {
        self.collaboration_start_allowed()?;
        if self.editor.dirty() || self.desktop.dirty() {
            return Err(Diagnostic::new("collab.save_first", "project"));
        }
        let protected = code.is_protected();
        let join = JoinSession {
            endpoint,
            code,
            pseudonym,
            expected_profile: None,
        };
        let session = if role == Role::Observer {
            Session::follow(join)
        } else {
            Session::join(join)
        }?;
        let report = if protected {
            self.mission_report()
        } else {
            None
        };
        self.collaboration.reset();
        self.collaboration.available = true;
        self.collaboration.role = Some(role);
        self.collaboration.protected = protected;
        self.collaboration.session = Some(session);
        self.collaboration.mission_to_submit = report;
        Ok(())
    }

    pub fn collaboration_endpoint(&self) -> Option<(SocketAddr, &Code)> {
        self.collaboration
            .listening
            .as_ref()
            .map(|(endpoint, code)| (*endpoint, code))
    }

    pub fn collaboration_revision(&self) -> Option<u64> {
        self.collaboration.ready.then_some(self.editor.revision())
    }

    fn collaboration_start_allowed(&self) -> Result<(), Diagnostic> {
        if self.mode != Mode::Design
            || self.collaboration.shared()
            || self.pending.is_some()
            || self.worker.pending_commands()
            || self.project_save_busy()
            || self.document_load.is_some()
            || self.runtime_busy()
            || self.session_busy()
        {
            return Err(Diagnostic::new("collab.waiting", "session"));
        }
        Ok(())
    }

    pub(super) fn close_collaboration_for_replacement(&mut self) {
        self.collaboration.reset();
    }

    pub(super) fn shared_edit(&mut self, edit: Edit) -> Result<(), Diagnostic> {
        let intent = Intent::try_from(edit)?;
        self.collaboration.submit(self.editor.revision(), intent)
    }

    pub(super) fn shared_history(&mut self, undo: bool) {
        let intent = if undo { Intent::Undo } else { Intent::Redo };
        self.error = self
            .collaboration
            .submit(self.editor.revision(), intent)
            .err()
            .map(|e| e.to_string());
    }

    pub(super) fn collaboration_reconcile_simulation(&mut self, changed_symbols: &BTreeSet<Id>) {
        let before = self.editor.project();
        let simulated = &self.worker.view.project;
        let devices = simulated
            .devices
            .iter()
            .filter_map(|update| {
                let original = before.device(&update.id)?;
                let symbol =
                    changed_symbols
                        .contains(&update.id)
                        .then(|| sns_collab::RuntimePresentation {
                            symbol: simulated.lan.get(&update.id).and_then(|lan| lan.symbol),
                        });
                if symbol.is_none()
                    && original.applications == update.applications
                    && original.files == update.files
                    && original.network.gateway == update.network.gateway
                    && original.network.firewall == update.network.firewall
                {
                    return None;
                }
                Some(sns_collab::RuntimeDevice {
                    device: update.id.clone(),
                    applications: update.applications.clone(),
                    files: update.files.clone(),
                    gateway: update.network.gateway.clone(),
                    firewall: update.network.firewall.clone(),
                    presentation: symbol,
                })
            })
            .collect::<Vec<_>>();
        if devices.is_empty() {
            return;
        }
        let result = self.collaboration.submit(
            self.editor.revision(),
            Intent::Runtime {
                devices,
                project_schema_version: simulated.schema_version,
                semantic_profile: simulated.semantic_profile.clone(),
            },
        );
        if let Err(error) = result {
            self.collaboration.problem = Some(error.code);
        }
    }

    pub(super) fn poll_collaboration(&mut self, ctx: &egui::Context) {
        let events = self
            .collaboration
            .session
            .as_mut()
            .map(Session::poll)
            .unwrap_or_default();
        for event in events {
            if self.mode == Mode::Simulation
                && matches!(event, SessionEvent::Snapshot(_) | SessionEvent::Accepted(_))
            {
                if self.collaboration.queued.len() == QUEUE_CAPACITY {
                    self.collaboration.queued.clear();
                    self.collaboration.needs_snapshot = true;
                }
                if !self.collaboration.needs_snapshot {
                    self.collaboration.queued.push_back(event);
                }
            } else {
                self.handle_collaboration(event);
            }
        }
        self.publish_classroom_projection();
        if self.mode != Mode::Simulation {
            while let Some(event) = self.collaboration.queued.pop_front() {
                self.handle_collaboration(event);
            }
            if self.collaboration.needs_snapshot
                && !self.collaboration.resync_requested
                && self.collaboration.send(Action::Snapshot).is_ok()
            {
                self.collaboration.resync_requested = true;
            }
            let target = self.draft.as_ref().map(|(device, _)| device.id.clone());
            self.collaboration.lease_request(target);
        }
        if self.collaboration.session.is_some() {
            ctx.request_repaint_after(Duration::from_millis(25));
        }
    }

    fn handle_collaboration(&mut self, event: SessionEvent) {
        match event {
            SessionEvent::Listening { endpoint, code } => {
                self.collaboration.listening = Some((endpoint, code))
            }
            SessionEvent::Joined(actor) => self.collaboration.actor = Some(actor),
            SessionEvent::Participants(participants) => {
                self.collaboration.participants = participants
            }
            SessionEvent::Snapshot(snapshot) => self.accept_shared_snapshot(&snapshot),
            SessionEvent::Lease(lease) => {
                self.collaboration
                    .leases
                    .insert(lease.device.clone(), lease);
            }
            SessionEvent::Projection(projection) => {
                if projection.follows(
                    self.collaboration.projection.as_ref(),
                    self.editor.revision(),
                ) {
                    self.collaboration.projection = Some(projection);
                }
            }
            SessionEvent::ReportReceived { pseudonym, report } => {
                self.collaboration.reports.push((pseudonym, report))
            }
            SessionEvent::ReportReceipt(receipt) => {
                if self.collaboration.report_pending.as_ref() == Some(&receipt.id) {
                    self.collaboration.report_pending = None;
                    self.collaboration.report_delivered = receipt.error.is_none();
                    self.collaboration.problem = receipt.error;
                }
            }
            SessionEvent::ClassroomError(code) => {
                self.collaboration.broadcast = false;
                self.collaboration.published = self
                    .collaboration
                    .projection
                    .clone()
                    .map(|confirmed| (self.worker.view.epoch, confirmed));
                self.collaboration.problem = Some(code);
            }
            SessionEvent::Accepted(accepted) => {
                let own = self.collaboration.actor.as_ref() == Some(&accepted.author);
                if own
                    && self
                        .collaboration
                        .pending
                        .as_ref()
                        .is_some_and(|request| request.command_id == accepted.request.command_id)
                {
                    self.collaboration.pending = None;
                }
                if !self.collaboration.ready || accepted.revision.0 < self.editor.revision() {
                    return;
                }
                let before = self.editor.revision();
                let old_draft = self
                    .draft
                    .as_ref()
                    .and_then(|(device, _)| self.project().device(&device.id))
                    .cloned();
                if let Err(error) = Replica::apply_to(&mut self.editor, &accepted) {
                    self.collaboration.problem = Some(error.code);
                    self.collaboration.needs_snapshot = true;
                    return;
                }
                if own {
                    match &accepted.request.intent {
                        Intent::Move { .. } | Intent::Align { .. }
                            if before < accepted.revision.0 =>
                        {
                            if self.collaboration.recent_moves.len() == 12 {
                                self.collaboration.recent_moves.pop_front();
                            }
                            self.collaboration
                                .recent_moves
                                .push_back(accepted.revision.0);
                        }
                        Intent::UndoSelection { revision } => self
                            .collaboration
                            .recent_moves
                            .retain(|old| *old != revision.0),
                        _ => {}
                    }
                    self.duplicate_omitted = accepted.outcome.omitted_links.len();
                    if !accepted.outcome.created.is_empty() {
                        self.selected.clone_from(&accepted.outcome.created);
                        self.fit = true;
                    }
                }
                if own
                    || old_draft
                        .as_ref()
                        .is_some_and(|old| self.project().device(&old.id) != Some(old))
                {
                    self.refresh_draft();
                }
            }
            SessionEvent::Rejected(rejected) => {
                if rejected.command_id.is_some() {
                    self.collaboration.pending = None;
                }
                self.collaboration.rejection = Some(rejected);
                self.collaboration.open = true;
            }
            SessionEvent::Closed(code) => {
                self.collaboration.session = None;
                self.collaboration.listening = None;
                self.collaboration.report_pending = None;
                self.collaboration.reports.clear();
                self.collaboration.projection = None;
                self.collaboration.published = None;
                self.collaboration.broadcast = false;
                if self.collaboration.pending.take().is_some() {
                    self.collaboration.problem = Some("collab.unconfirmed_edit".into());
                } else {
                    self.collaboration.problem = Some(code.into());
                }
                self.collaboration.open = true;
                if self.collaboration.is_participant() && self.collaboration.ready {
                    self.collaboration.offline = true;
                } else {
                    self.collaboration.role = None;
                    self.collaboration.ready = false;
                }
            }
        }
    }

    fn accept_shared_snapshot(&mut self, snapshot: &Snapshot) {
        if self.collaboration.ready
            && (snapshot.project.project_id != self.project().project_id
                || snapshot.revision.0 < self.editor.revision())
        {
            return;
        }
        match snapshot.editor() {
            Ok(mut editor) => {
                if !self.collaboration.ready && self.collaboration.is_participant() {
                    editor.mark_unsaved();
                    let collaboration = std::mem::take(&mut self.collaboration);
                    self.install_document(editor, None);
                    self.collaboration = collaboration;
                } else if editor.revision() != self.editor.revision()
                    || editor.project() != self.project()
                {
                    editor.mark_unsaved();
                    self.editor = editor;
                    self.refresh_draft();
                }
                self.collaboration.ready = true;
                self.collaboration.needs_snapshot = false;
                self.collaboration.resync_requested = false;
            }
            Err(error) => {
                self.collaboration.problem = Some(error.code);
                self.collaboration.needs_snapshot = true;
            }
        }
    }

    pub(super) fn collaboration_has_lease(&self, device: &Id) -> bool {
        !self.collaboration.shared()
            || self.collaboration.ready
                && !self.collaboration.offline
                && self
                    .collaboration
                    .leases
                    .get(device)
                    .and_then(|lease| lease.owner.as_ref())
                    == self.collaboration.actor.as_ref()
    }

    pub(super) fn collaboration_lease_label(&self, device: &Id) -> Option<&str> {
        let owner = self.collaboration.leases.get(device)?.owner.as_ref()?;
        self.collaboration
            .participants
            .get(owner)
            .map(String::as_str)
    }

    pub(super) fn collaboration_toolbar(&mut self, ui: &mut egui::Ui) {
        if !self.collaboration.available
            || (self.mode != Mode::Design && !self.collaboration.shared())
        {
            return;
        }
        if ui.button(self.language.text("collab.open")).clicked() {
            self.collaboration.open = !self.collaboration.open;
        }
        if self.collaboration.shared() {
            ui.label(self.collaboration_status());
        }
    }

    fn collaboration_status(&self) -> String {
        let l = self.language;
        if self.collaboration.offline {
            return l.text("collab.offline").into();
        }
        if !self.collaboration.ready || self.collaboration.pending.is_some() {
            return l.text("collab.waiting").into();
        }
        l.format(
            "collab.revision",
            &[("revision", &self.editor.revision().to_string())],
        )
        .unwrap()
    }

    pub(super) fn collaboration_window(&mut self, ctx: &egui::Context) {
        if !self.collaboration.open {
            return;
        }
        let l = self.language;
        let mut open = true;
        let mut start = None;
        let mut leave = false;
        let mut copy = false;
        let mut exclude = None;
        let mut review = None;
        let mut classroom = classroom_ui::ClassroomActions::default();
        egui::Window::new(l.text("collab.open"))
            .id(egui::Id::unique("local-collaboration"))
            .default_width(420.)
            .open(&mut open)
            .show(ctx, |ui| {
                if self.collaboration.shared() {
                    let host = self.collaboration.role == Some(Role::Host);
                    ui.label(l.text(match self.collaboration.role {
                        Some(Role::Host) => "collab.host_role",
                        Some(Role::Observer) => "collab.observer_role",
                        _ => "collab.participant_role",
                    }));
                    ui.label(self.collaboration_status());
                    if let Some((endpoint, code)) = self.collaboration_endpoint() {
                        if code.is_protected() {
                            ui.label(format!("{} · {endpoint}", l.text("collab.address")));
                            if ui.button(l.text("collab.copy_invitation")).clicked() {
                                ui.ctx().copy_text(code.as_str().to_owned());
                            }
                        } else {
                            let copyable = format!("{endpoint} / {}", code.as_str());
                            ui.add(
                                egui::TextEdit::singleline(&mut copyable.as_str())
                                    .desired_width(f32::INFINITY),
                            );
                        }
                    }
                    for (actor, name) in &self.collaboration.participants {
                        ui.horizontal(|ui| {
                            ui.label(name);
                            if host
                                && Some(actor) != self.collaboration.actor.as_ref()
                                && ui.button(l.text("collab.exclude")).clicked()
                            {
                                exclude = Some(actor.clone());
                            }
                        });
                    }
                    classroom = self.classroom_controls(ui, host);
                    if self.collaboration.copy_required()
                        && ui.button(l.text("collab.save_copy")).clicked()
                    {
                        copy = true;
                    }
                    if !self.collaboration.offline
                        && ui
                            .button(l.text(if host { "collab.close" } else { "collab.leave" }))
                            .clicked()
                    {
                        leave = true;
                    }
                } else {
                    ui.label(l.text("collab.local_notice"));
                    let address = ui.label(l.text("collab.address"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.collaboration.endpoint)
                            .hint_text("127.0.0.1:9456"),
                    )
                    .labelled_by(address.id);
                    let pseudonym = ui.label(l.text("collab.pseudonym"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.collaboration.pseudonym)
                            .char_limit(32),
                    )
                    .labelled_by(pseudonym.id);
                    let code = ui.label(l.text("collab.code"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.collaboration.code)
                            .char_limit(48)
                            .password(true),
                    )
                    .labelled_by(code.id);
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(l.text("collab.host")).clicked() {
                            start = Some(StartSession::Team);
                        }
                        if ui.button(l.text("collab.host_classroom")).clicked() {
                            start = Some(StartSession::Classroom);
                        }
                        if ui.button(l.text("collab.join")).clicked() {
                            start = Some(StartSession::Join);
                        }
                        if ui.button(l.text("collab.follow")).clicked() {
                            start = Some(StartSession::Follow);
                        }
                    });
                }
                if let Some(rejected) = &self.collaboration.rejection {
                    ui.separator();
                    ui.label(l.describe_error(&rejected.code));
                    if let Some(author) = rejected
                        .author
                        .as_ref()
                        .and_then(|actor| self.collaboration.participants.get(actor))
                    {
                        ui.label(
                            l.format("collab.conflict_author", &[("name", author)])
                                .unwrap(),
                        );
                    }
                    for entity in &rejected.entities {
                        ui.label(
                            self.project()
                                .device(entity)
                                .map_or(entity.as_str(), |device| device.label.as_str()),
                        );
                    }
                    if ui.button(l.text("collab.review")).clicked() {
                        review = Some(
                            rejected
                                .entities
                                .iter()
                                .find(|id| self.project().device(id).is_some())
                                .cloned(),
                        );
                    }
                }
                if let Some(problem) = &self.collaboration.problem {
                    ui.label(l.describe_error(problem));
                }
            });
        self.collaboration.open = open;
        if let Some(role) = start {
            let default = if matches!(role, StartSession::Team | StartSession::Classroom) {
                "127.0.0.1:9456"
            } else {
                ""
            };
            let address = self.collaboration.endpoint.trim();
            let address = if address.is_empty() { default } else { address };
            let name = self.collaboration.pseudonym.trim();
            let name = if name.is_empty() {
                l.text("collab.default_name")
            } else {
                name
            }
            .to_owned();
            let result = address
                .parse()
                .map_err(|_| Diagnostic::new("collab.invalid_address", "session"))
                .and_then(|address| match role {
                    StartSession::Team => self.host_collaboration(address, name),
                    StartSession::Classroom => self.host_classroom(address, name),
                    StartSession::Join => {
                        let code = Code::parse(&self.collaboration.code)?;
                        self.join_collaboration(address, code, name)
                    }
                    StartSession::Follow => {
                        let code = Code::parse(&self.collaboration.code)?;
                        self.follow_collaboration(address, code, name)
                    }
                });
            self.collaboration.problem = result.err().map(|error| error.code);
        }
        if let Some(actor) = exclude {
            let _ = self.collaboration.send(Action::Exclude(actor));
        }
        if let Some(enabled) = classroom.broadcast {
            self.collaboration.problem = self
                .broadcast_classroom_simulation(enabled)
                .err()
                .map(|error| error.code);
        }
        if classroom.hand_in {
            self.collaboration.problem =
                self.hand_in_mission_report().err().map(|error| error.code);
        }
        if let Some(revision) = classroom.undo_revision {
            self.collaboration.problem = self
                .undo_collaboration_revision(revision)
                .err()
                .map(|error| error.code);
        }
        if copy {
            self.save(true);
        }
        if leave {
            if self.collaboration.is_participant() {
                self.handle_collaboration(SessionEvent::Closed("collab.closed"));
            } else {
                self.collaboration.reset();
            }
        }
        if let Some(entity) = review {
            self.collaboration.rejection = None;
            if let Some(id) = entity {
                self.select(id, false);
                let _ = self.collaboration.send(Action::Lease(LeaseRequest {
                    device: self
                        .draft
                        .as_ref()
                        .expect("selected equipment")
                        .0
                        .id
                        .clone(),
                    action: LeaseAction::Acquire,
                }));
            }
            self.collaboration.open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{
        Harness,
        kittest::{NodeT as _, Queryable as _},
    };
    use std::time::Instant;

    fn fixture() -> Project {
        sns_project::parse_project(include_bytes!("../../../../fixtures/valid/lan.json")).unwrap()
    }

    fn harness(app: Workbench) -> Harness<'static, Workbench> {
        Harness::builder()
            .with_size((1400., 900.))
            .build_ui_state(|ui, state| state.show(ui), app)
    }

    #[track_caller]
    fn wait(harness: &mut Harness<'_, Workbench>, condition: impl Fn(&Workbench) -> bool) {
        wait_for(harness, "collaboration event", condition);
    }

    #[track_caller]
    fn wait_for(
        harness: &mut Harness<'_, Workbench>,
        phase: &str,
        condition: impl Fn(&Workbench) -> bool,
    ) {
        let limit = Instant::now() + Duration::from_secs(5);
        loop {
            harness.step();
            let state = harness.state();
            if condition(state) {
                // The window opened by an event needs another frame to expose
                // its controls in AccessKit.
                harness.step();
                return;
            }
            let collaboration = &state.collaboration;
            assert!(
                Instant::now() < limit,
                "{phase}: language={:?}, diagram={}, role={:?}, actor={:?}, revision={:?}, \
                 online={}, worker_pending={}, request={:?}, rejection={:?}, problem={:?}",
                state.language,
                state.art.diagram,
                collaboration.role,
                collaboration.actor,
                state.collaboration_revision(),
                collaboration.session.is_some() && !collaboration.offline,
                state.worker.pending_commands(),
                collaboration
                    .pending
                    .as_ref()
                    .map(|request| (&request.command_id, request.base_revision)),
                collaboration
                    .rejection
                    .as_ref()
                    .map(|rejection| (&rejection.code, &rejection.command_id)),
                collaboration.problem,
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn pair(
        language: Language,
        diagram: bool,
    ) -> (Harness<'static, Workbench>, Harness<'static, Workbench>) {
        let mut first = Workbench::from_project(fixture()).unwrap();
        first.choose_language(language);
        first.choose_representation(diagram);
        first
            .host_collaboration("127.0.0.1:0".parse().unwrap(), "Desk A".into())
            .unwrap();
        let mut first = harness(first);
        wait_for(
            &mut first,
            "host publishes its initial snapshot",
            |workbench| {
                workbench.collaboration_revision() == Some(0)
                    && workbench.collaboration_endpoint().is_some()
                    && !workbench.worker.pending_commands()
            },
        );
        let (address, code) = first.state().collaboration_endpoint().unwrap();
        let mut second = Workbench::new().unwrap();
        second.choose_language(language);
        second.choose_representation(diagram);
        second
            .join_collaboration(address, code.clone(), "Desk B".into())
            .unwrap();
        let mut second = harness(second);
        wait_for(
            &mut second,
            "guest installs its initial snapshot and worker",
            |workbench| {
                workbench.collaboration_revision() == Some(0)
                    && workbench.collaboration.actor.is_some()
                    && !workbench.worker.pending_commands()
            },
        );
        (first, second)
    }

    #[test]
    fn following_a_protected_class_shows_the_host_run_and_hands_in_only_on_action() {
        let language = Language::Fr;
        let mut teacher = Workbench::from_project(fixture()).unwrap();
        teacher.choose_language(language);
        teacher
            .host_classroom("127.0.0.1:0".parse().unwrap(), "Enseignant".into())
            .unwrap();
        let mut teacher = harness(teacher);
        wait(&mut teacher, |workbench| {
            workbench.collaboration_revision() == Some(0)
        });
        let (endpoint, invitation) = teacher.state().collaboration_endpoint().unwrap();

        let mut student = Workbench::new().unwrap();
        student.choose_language(language);
        let project = student.mission_project(0).unwrap();
        student.install_document(Editor::new(project).unwrap(), None);
        student.begin_mission(0);
        student.wait_for_worker().unwrap();
        let report = student.mission_report().unwrap();
        student
            .follow_collaboration(endpoint, invitation.clone(), "Poste anonyme".into())
            .unwrap();
        student.collaboration.open = true;
        let mut student = harness(student);
        wait(&mut student, |workbench| {
            workbench.collaboration_revision() == Some(0)
        });
        assert!(teacher.state().collaboration.reports.is_empty());
        student.get_by_label(language.text("collab.observer_role"));
        student.state_mut().set_mode(Mode::Simulation);
        assert_eq!(student.state().mode, Mode::Design);
        assert_eq!(
            student.state().error.as_deref(),
            Some("collab.observer_read_only")
        );
        student.state_mut().error = None;

        teacher.state_mut().set_mode(Mode::Simulation);
        teacher.state_mut().wait_for_worker().unwrap();
        teacher
            .state_mut()
            .broadcast_classroom_simulation(true)
            .unwrap();
        teacher
            .state_mut()
            .worker
            .submit(Job::Command(Command::Ping {
                source: Id::new("host-a").unwrap(),
                destination: "192.168.1.3".into(),
                ttl: 64,
            }));
        teacher.state_mut().worker.submit(Job::Running(true));
        let echo_reply = |projection: &Projection| {
            projection.simulation.as_ref().is_some_and(|state| {
                state
                    .events
                    .iter()
                    .any(|event| event.kind == "icmp.echo.reply")
            })
        };
        wait(&mut teacher, |workbench| {
            workbench.classroom_projection().is_some_and(echo_reply)
        });
        wait(&mut student, |workbench| {
            workbench.classroom_projection().is_some_and(echo_reply)
        });
        assert_eq!(
            student.state().classroom_projection(),
            teacher.state().classroom_projection()
        );
        assert!(
            !student
                .state()
                .trace()
                .iter()
                .any(|event| event.kind == "icmp.echo.reply")
        );
        student.get_by_label(language.text("collab.shared_simulation"));
        #[cfg(feature = "ui-snapshots")]
        if let Some(path) = std::env::var_os("SNS_CLASSROOM_PROOF") {
            student.render().unwrap().save(path).unwrap();
        }

        student
            .get_by_label(language.text("collab.hand_in_report"))
            .click();
        student.step();
        wait(&mut teacher, |workbench| {
            workbench.collaboration.reports.len() == 1
        });
        wait(&mut student, |workbench| {
            workbench.collaboration.report_delivered
        });
        let (name, payload) = &teacher.state().collaboration.reports[0];
        assert_eq!(name, "Poste anonyme");
        assert_eq!(payload.mission, report.mission);
        assert!(
            !serde_json::to_string(teacher.state().project())
                .unwrap()
                .contains(name)
        );

        let host = teacher.state_mut();
        let sequence = host.collaboration.published.as_ref().unwrap().1.sequence;
        host.collaboration.sent_at = Some(Instant::now());
        host.worker.view.now += 1;
        host.publish_classroom_projection();
        assert_eq!(
            host.collaboration.published.as_ref().unwrap().1.sequence,
            sequence
        );

        teacher.state_mut().set_mode(Mode::Design);
        wait(&mut student, |workbench| {
            workbench
                .classroom_projection()
                .is_some_and(|projection| projection.simulation.is_none())
        });
    }

    #[test]
    fn two_workbenches_explain_a_conflict_and_complete_the_edit_in_six_languages_and_views() {
        #[cfg(feature = "ui-snapshots")]
        let mut snapshots = egui_kittest::SnapshotResults::new();
        let device_id = Id::new("host-a").unwrap();
        for language in Language::ALL {
            for diagram in [false, true] {
                let (mut first, mut second) = pair(language, diagram);
                first.state_mut().select(device_id.clone(), false);
                wait_for(&mut first, "host obtains the device lease", |workbench| {
                    workbench.collaboration_revision() == Some(0)
                        && workbench.collaboration_has_lease(&device_id)
                        && workbench.collaboration_lease_label(&device_id) == Some("Desk A")
                });
                second.state_mut().select(device_id.clone(), false);
                wait_for(
                    &mut second,
                    "guest receives the read-only lease decision",
                    |workbench| {
                        workbench.collaboration_lease_label(&device_id) == Some("Desk A")
                            && workbench
                                .collaboration
                                .rejection
                                .as_ref()
                                .is_some_and(|rejected| {
                                    rejected.code == "collab.lease_held"
                                        && rejected.entities.contains(&device_id)
                                })
                    },
                );
                assert!(!second.state().collaboration_has_lease(&device_id));
                second.get_by_label(language.text("collab.read_only"));
                let badge = language
                    .format("collab.lease_label", &[("name", "Desk A")])
                    .unwrap();
                second.get_by_label(badge.as_str());

                let (mut device, lan) = first.state().draft.clone().unwrap();
                device.label = "Travail courant".into();
                let movement = Position {
                    device_id: device_id.clone(),
                    x: 80.,
                    y: 270.,
                };
                second
                    .state_mut()
                    .commit_edit(Edit::Move(vec![movement.clone()]))
                    .unwrap();
                // Let the worker accept the guest's move, but keep the host's
                // workbench on its original draft until it submits that draft.
                wait_for(
                    &mut second,
                    "guest move is acknowledged at revision 1",
                    |workbench| {
                        workbench.collaboration_revision() == Some(1)
                            && workbench.collaboration.pending.is_none()
                            && workbench.project().layout.devices.contains(&movement)
                    },
                );
                assert_eq!(first.state().collaboration_revision(), Some(0));
                first
                    .state_mut()
                    .commit_edit(Edit::Configure(Box::new(device), lan))
                    .unwrap();
                let request = first.state().collaboration.pending.as_ref().unwrap();
                assert_eq!(request.base_revision, Decimal(0));
                let obsolete = request.command_id.clone();
                wait_for(
                    &mut first,
                    "host receives the stale configuration conflict",
                    |workbench| {
                        workbench.collaboration_revision() == Some(1)
                            && workbench.collaboration.pending.is_none()
                            && workbench.collaboration.rejection.as_ref().is_some_and(|r| {
                                r.code == "collab.conflict"
                                    && r.command_id.as_ref() == Some(&obsolete)
                            })
                    },
                );
                assert_eq!(first.state().collaboration_revision(), Some(1));
                assert_eq!(
                    first
                        .state()
                        .collaboration
                        .rejection
                        .as_ref()
                        .unwrap()
                        .author,
                    second.state().collaboration.actor
                );
                first.get_by_label_contains(language.text("collab.conflict"));
                let author = language
                    .format("collab.conflict_author", &[("name", "Desk B")])
                    .unwrap();
                first.get_by_label(author.as_str());
                #[cfg(feature = "ui-snapshots")]
                if (language == Language::Fr && diagram) || (language == Language::De && !diagram) {
                    first.state_mut().collaboration.listening = Some((
                        "127.0.0.1:9456".parse().unwrap(),
                        Code::parse("ABCDE234").unwrap(),
                    ));
                    first.step();
                    first.snapshot(if diagram {
                        "j9-collaboration-conflict-diagram-fr"
                    } else {
                        "j9-collaboration-conflict-icons-de"
                    });
                    snapshots.extend(first.take_snapshot_results());
                }
                let review = first.get_by_label(language.text("collab.review"));
                review.focus();
                first.step();
                assert!(
                    first
                        .get_by_label(language.text("collab.review"))
                        .accesskit_node()
                        .is_focused()
                );
                first.key_press(egui::Key::Enter);
                wait_for(
                    &mut first,
                    "keyboard review returns to the current device",
                    |workbench| {
                        workbench.collaboration.rejection.is_none()
                            && workbench.collaboration_has_lease(&device_id)
                            && workbench
                                .draft
                                .as_ref()
                                .is_some_and(|(draft, _)| draft.id == device_id)
                    },
                );
                let (mut device, lan) = first.state().draft.clone().unwrap();
                device.label = "Travail repris".into();
                first
                    .state_mut()
                    .commit_edit(Edit::Configure(Box::new(device), lan))
                    .unwrap();
                wait_for(
                    &mut first,
                    "host retry is acknowledged at revision 2",
                    |workbench| {
                        workbench.collaboration_revision() == Some(2)
                            && workbench.collaboration.pending.is_none()
                    },
                );
                wait_for(
                    &mut second,
                    "guest receives the retried configuration",
                    |workbench| workbench.collaboration_revision() == Some(2),
                );
                assert_eq!(first.state().project(), second.state().project());
                assert!(first.state().project().layout.devices.contains(&movement));
                assert_eq!(
                    first.state().project().device(&device_id).unwrap().label,
                    "Travail repris"
                );
            }
        }
    }

    #[test]
    fn simulation_file_conflict_preserves_accepted_copies_and_allows_retry() {
        let (mut host, mut guest) = pair(Language::Fr, true);
        let device = Id::new("host-a").unwrap();
        let application = Id::new("atelier-editor").unwrap();
        let write = |data: &str, overwrite| AppCommand::File {
            application: application.clone(),
            command: FileCommand::Write {
                path: "/atelier.txt".into(),
                media_type: "text/plain".into(),
                data_base64: data.into(),
                overwrite,
            },
        };
        let send = |workbench: &mut Workbench, command| {
            workbench.worker.submit(Job::Command(Command::App {
                device: device.clone(),
                command,
            }));
            workbench.wait_for_worker().unwrap();
        };
        let at_revision = |revision| {
            move |workbench: &Workbench| workbench.collaboration_revision() == Some(revision)
        };

        guest.state_mut().select(device.clone(), false);
        wait(&mut guest, |workbench| {
            workbench.collaboration_has_lease(&device)
        });
        guest.state_mut().set_mode(Mode::Simulation);
        guest.state_mut().wait_for_worker().unwrap();
        send(
            guest.state_mut(),
            AppCommand::Install {
                application: application.clone(),
                software: Software::TextEditor,
            },
        );
        send(guest.state_mut(), write("b2s=", false));
        assert!(
            guest
                .state()
                .project()
                .device(&device)
                .unwrap()
                .files
                .is_empty()
        );
        guest.state_mut().set_mode(Mode::Design);
        wait(&mut guest, at_revision(1));
        wait(&mut host, at_revision(1));
        assert_eq!(host.state().project(), guest.state().project());
        let first_file = &host.state().project().device(&device).unwrap().files[0];
        assert_eq!(first_file.path, "/atelier.txt");
        assert_eq!(first_file.data_base64, "b2s=");

        guest.state_mut().set_mode(Mode::Simulation);
        guest.state_mut().wait_for_worker().unwrap();
        send(guest.state_mut(), write("cmVwcmlz", true));
        let position = Position {
            device_id: device.clone(),
            x: 200.,
            y: 140.,
        };
        host.state_mut()
            .commit_edit(Edit::Move(vec![position.clone()]))
            .unwrap();
        wait(&mut host, at_revision(2));
        wait(&mut guest, |workbench| {
            workbench.collaboration.queued.len() == 1
        });
        assert_eq!(guest.state().collaboration_revision(), Some(1));
        guest.state_mut().set_mode(Mode::Design);
        wait(&mut guest, |workbench| {
            workbench.collaboration.rejection.is_some()
        });
        let rejection = guest.state().collaboration.rejection.as_ref().unwrap();
        assert_eq!(rejection.code, "collab.conflict");
        assert_eq!(rejection.author, host.state().collaboration.actor);
        assert_eq!(rejection.conflicting_revision, Some(Decimal(2)));
        assert_eq!(rejection.entities, BTreeSet::from([device.clone()]));
        assert_eq!(guest.state().collaboration_revision(), Some(2));
        assert_eq!(host.state().project(), guest.state().project());
        assert_eq!(
            guest.state().project().device(&device).unwrap().files[0].data_base64,
            "b2s="
        );

        guest
            .get_by_label(Language::Fr.text("collab.review"))
            .focus();
        guest.step();
        guest.key_press(egui::Key::Enter);
        guest.step();
        assert!(guest.state().collaboration.rejection.is_none());
        guest.state_mut().set_mode(Mode::Simulation);
        guest.state_mut().wait_for_worker().unwrap();
        send(guest.state_mut(), write("cmVwcmlz", true));
        guest.state_mut().set_mode(Mode::Design);
        wait(&mut guest, at_revision(3));
        wait(&mut host, at_revision(3));
        assert_eq!(host.state().project(), guest.state().project());
        let final_project = guest.state().project().clone();
        assert!(final_project.layout.devices.contains(&position));
        assert_eq!(
            final_project.device(&device).unwrap().files[0].data_base64,
            "cmVwcmlz"
        );

        let directory = tempfile::tempdir().unwrap();
        let host_copy = directory.path().join("host.sinesi");
        let guest_copy = directory.path().join("guest.sinesi");
        host.state_mut().save_project_to(host_copy.clone()).unwrap();
        guest
            .state_mut()
            .save_project_to(guest_copy.clone())
            .unwrap();
        drop(host);
        wait(&mut guest, |workbench| workbench.collaboration.offline);
        let recovered_copy = directory.path().join("guest-recovered.sinesi");
        guest
            .state_mut()
            .save_project_to(recovered_copy.clone())
            .unwrap();
        assert!(guest.state().collaboration_revision().is_none());
        let host_bytes = std::fs::read(&host_copy).unwrap();
        for copy in [host_copy, guest_copy, recovered_copy] {
            assert_eq!(std::fs::read(&copy).unwrap(), host_bytes);
            let reopened = sns_project::load_project(&copy).unwrap();
            assert_eq!(reopened, final_project);
        }
    }

    #[test]
    fn a_participant_keeps_the_copy_through_local_simulation_and_after_host_loss() {
        let (mut host, mut guest) = pair(Language::Fr, true);
        let target = Id::new("host-a").unwrap();
        guest.state_mut().set_mode(Mode::Simulation);
        guest.state_mut().wait_for_worker().unwrap();
        host.state_mut()
            .commit_edit(Edit::Move(vec![Position {
                device_id: target.clone(),
                x: 200.,
                y: 140.,
            }]))
            .unwrap();
        wait(&mut host, |workbench| {
            workbench.collaboration_revision() == Some(1)
        });
        wait(&mut guest, |workbench| {
            workbench.collaboration.queued.len() == 1
        });
        assert_eq!(guest.state().collaboration_revision(), Some(0));
        drop(host);
        wait(&mut guest, |workbench| workbench.collaboration.offline);
        guest.state_mut().set_mode(Mode::Design);
        wait(&mut guest, |workbench| {
            workbench.collaboration_revision() == Some(1)
        });
        let edit = Edit::Move(vec![Position {
            device_id: target,
            x: 235.,
            y: 240.,
        }]);
        assert_eq!(
            guest
                .state_mut()
                .commit_edit(edit.clone())
                .unwrap_err()
                .code,
            "collab.save_copy_first"
        );
        let directory = tempfile::tempdir().unwrap();
        let copy = directory.path().join("copy.sinesi");
        guest.state_mut().save_project_to(copy.clone()).unwrap();
        assert_eq!(
            sns_project::load_project(&copy).unwrap(),
            *guest.state().project()
        );
        assert!(guest.state().collaboration_revision().is_none());
        guest.state_mut().commit_edit(edit).unwrap();
        assert_ne!(
            sns_project::load_project(&copy).unwrap(),
            *guest.state().project()
        );
    }
}
