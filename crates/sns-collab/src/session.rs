use crate::{classroom::*, wire::*};
use sha2::{Digest, Sha256};
use sns_model::{Decimal, Diagnostic, Id, Position};
use sns_topology::{Edit, EditScope, Editor};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

// Keep command receipts for the entire session. Once full, the host can save
// and start a new session without silently forgetting which commands ran.
const MAX_COMMANDS: usize = 512;
const HISTORY_DEPTH: usize = 100;

#[derive(Clone, Debug)]
pub enum Decision {
    Accepted(Arc<Accepted>),
    Rejected(Arc<Rejected>),
}

#[derive(Clone, Debug)]
struct Receipt {
    digest: [u8; 32],
    decision: Decision,
}

#[derive(Clone, Debug)]
struct Change {
    revision: u64,
    author: Id,
    scope: EditScope,
    inverse_positions: Option<Vec<Position>>,
}

pub struct Host {
    editor: Editor,
    initial_revision: u64,
    participants: BTreeMap<Id, String>,
    observers: BTreeSet<Id>,
    projection: Option<Projection>,
    reports: BTreeMap<(Id, Id), MissionSubmission>,
    owner: Id,
    next_participant: u64,
    leases: BTreeMap<Id, (Id, u64)>,
    receipts: BTreeMap<(Id, Id), Receipt>,
    changes: Vec<Change>,
    undo_authors: Vec<Id>,
    redo_authors: Vec<Id>,
}

impl Host {
    pub fn from_project(
        project: sns_model::Project,
        revision: u64,
        serial: u64,
        pseudonym: String,
    ) -> Result<Self, Diagnostic> {
        Self::new(Editor::replica(project, revision, serial)?, pseudonym)
    }

    pub fn new(editor: Editor, pseudonym: String) -> Result<Self, Diagnostic> {
        if !valid_pseudonym(&pseudonym) {
            return Err(Diagnostic::new("collab.invalid_message", "pseudonym"));
        }
        let snapshot = Snapshot::new(&editor)?;
        // Use the same project limit, revision range and layout at both ends.
        snapshot.editor()?;
        let owner = participant_id(1);
        Ok(Self {
            initial_revision: editor.revision(),
            editor,
            participants: BTreeMap::from([(owner.clone(), pseudonym)]),
            observers: BTreeSet::new(),
            projection: None,
            reports: BTreeMap::new(),
            owner,
            next_participant: 2,
            leases: BTreeMap::new(),
            receipts: BTreeMap::new(),
            changes: Vec::new(),
            undo_authors: Vec::new(),
            redo_authors: Vec::new(),
        })
    }

    pub fn owner(&self) -> &Id {
        &self.owner
    }

    pub fn editor(&self) -> &Editor {
        &self.editor
    }

    pub fn into_editor(self) -> Editor {
        self.editor
    }

    pub fn snapshot(&self) -> Result<Snapshot, Diagnostic> {
        Snapshot::new(&self.editor)
    }

    pub fn participants(&self) -> &BTreeMap<Id, String> {
        &self.participants
    }

    pub fn join(&mut self, version: u32, request: Join) -> Result<Id, Rejected> {
        self.admit(version, request, false)
    }

    pub fn follow(&mut self, version: u32, request: Join) -> Result<Id, Rejected> {
        self.admit(version, request, true)
    }

    fn admit(&mut self, version: u32, request: Join, observer: bool) -> Result<Id, Rejected> {
        let project = self.editor.project();
        let code = if version != VERSION
            || request.semantic_profile != project.semantic_profile
            || request.project_schema_version != project.schema_version
        {
            "collab.incompatible_version"
        } else if !valid_pseudonym(&request.pseudonym) {
            "collab.invalid_message"
        } else if self.participants.len() >= MAX_CLASSROOM_PARTICIPANTS
            || !observer && self.participants.len() - self.observers.len() >= MAX_PARTICIPANTS
        {
            "collab.session_full"
        } else {
            let id = participant_id(self.next_participant);
            self.next_participant += 1;
            self.participants.insert(id.clone(), request.pseudonym);
            if observer {
                self.observers.insert(id.clone());
            }
            return Ok(id);
        };
        Err(self.rejection(None, code, BTreeSet::new(), None, None))
    }

    pub fn projection(&self) -> Option<&Projection> {
        self.projection
            .as_ref()
            .filter(|value| value.revision.0 == self.editor.revision())
    }

    pub fn publish(&mut self, author: &Id, projection: Projection) -> Result<(), Diagnostic> {
        if author != &self.owner
            || !projection.follows(self.projection.as_ref(), self.editor.revision())
        {
            return Err(Diagnostic::new("collab.projection_refused", "projection"));
        }
        self.projection = Some(projection);
        Ok(())
    }

    /// Returns true only for a newly stored report. Identity stays in session memory.
    pub fn submit_report(
        &mut self,
        author: &Id,
        report: &MissionSubmission,
    ) -> Result<bool, &'static str> {
        if author == &self.owner || !self.participants.contains_key(author) {
            return Err("collab.not_joined");
        }
        if !report.valid() {
            return Err("collab.invalid_message");
        }
        let key = (author.clone(), report.id.clone());
        if let Some(previous) = self.reports.get(&key) {
            return if previous == report {
                Ok(false)
            } else {
                Err("collab.command_id_reused")
            };
        }
        if self.reports.len() == MAX_CLASSROOM_REPORTS {
            return Err("collab.report_limit");
        }
        self.reports.insert(key, report.clone());
        Ok(true)
    }

    pub fn leave(&mut self, author: &Id) -> Vec<LeaseState> {
        if author == &self.owner || self.participants.remove(author).is_none() {
            return Vec::new();
        }
        self.observers.remove(author);
        let devices = self
            .leases
            .iter()
            .filter(|(_, (actor, _))| actor == author)
            .map(|(device, _)| device.clone())
            .collect::<Vec<_>>();
        devices
            .into_iter()
            .map(|device| self.release(device))
            .collect()
    }

    pub fn expire(&mut self, now_ms: u64) -> Vec<LeaseState> {
        let expired = self
            .leases
            .iter()
            .filter(|(device, (_, deadline))| {
                *deadline <= now_ms || self.editor.project().device(device).is_none()
            })
            .map(|(device, _)| device.clone())
            .collect::<Vec<_>>();
        expired
            .into_iter()
            .map(|device| self.release(device))
            .collect()
    }

    fn release(&mut self, device: Id) -> LeaseState {
        self.leases.remove(&device);
        LeaseState {
            device,
            owner: None,
            expires_at_ms: None,
        }
    }

    pub fn lease(
        &mut self,
        author: &Id,
        request: LeaseRequest,
        now_ms: u64,
    ) -> Result<LeaseState, Rejected> {
        let device = request.device;
        if !self.participants.contains_key(author) {
            return Err(self.rejection(None, "collab.not_joined", BTreeSet::new(), None, None));
        }
        if self.observers.contains(author) {
            return Err(self.rejection(
                None,
                "collab.observer_read_only",
                BTreeSet::new(),
                None,
                None,
            ));
        }
        if self.editor.project().device(&device).is_none() {
            return Err(self.rejection(
                None,
                "collab.conflict",
                BTreeSet::from([device]),
                None,
                None,
            ));
        }
        if let Some((holder, deadline)) = self.leases.get(&device)
            && *deadline > now_ms
            && holder != author
        {
            return Err(self.rejection(
                None,
                "collab.lease_held",
                BTreeSet::from([device]),
                Some(holder),
                None,
            ));
        }
        if request.action == LeaseAction::Release {
            return Ok(self.release(device));
        }
        Ok(self.renew(author, device, now_ms))
    }

    fn renew(&mut self, author: &Id, device: Id, now_ms: u64) -> LeaseState {
        let deadline = now_ms.saturating_add(LEASE_MS);
        self.leases
            .insert(device.clone(), (author.clone(), deadline));
        LeaseState {
            device,
            owner: Some(author.clone()),
            expires_at_ms: Some(Decimal(deadline)),
        }
    }

    pub fn lease_states(&self, now_ms: u64) -> Vec<LeaseState> {
        self.leases
            .iter()
            .filter(|(device, (_, deadline))| {
                *deadline > now_ms && self.editor.project().device(device).is_some()
            })
            .map(|(device, (owner, deadline))| LeaseState {
                device: device.clone(),
                owner: Some(owner.clone()),
                expires_at_ms: Some(Decimal(*deadline)),
            })
            .collect()
    }

    /// The second value is true when this was a repeat of a recorded result.
    pub fn submit(&mut self, author: &Id, request: Request, now_ms: u64) -> (Decision, bool) {
        let reject = |host: &Self, code: &str| {
            Decision::Rejected(Arc::new(host.rejection(
                Some(&request),
                code,
                BTreeSet::new(),
                None,
                None,
            )))
        };
        if !self.participants.contains_key(author) {
            return (reject(self, "collab.not_joined"), false);
        }
        if self.observers.contains(author) {
            return (reject(self, "collab.observer_read_only"), false);
        }
        let key = (author.clone(), request.command_id.clone());
        let Ok(payload) = canonical_bytes(&request) else {
            return (reject(self, "collab.invalid_message"), false);
        };
        if payload.len() > MAX_FRAME_BYTES - 128 {
            return (reject(self, "collab.message_too_large"), false);
        }
        let digest = Sha256::digest(&payload).into();
        if let Some(receipt) = self.receipts.get(&key) {
            return if receipt.digest == digest {
                (receipt.decision.clone(), true)
            } else {
                (reject(self, "collab.command_id_reused"), false)
            };
        }
        if self
            .projection()
            .is_some_and(|projection| projection.simulation.is_some())
        {
            return (reject(self, "collab.simulation_locked"), false);
        }
        if self.receipts.len() == MAX_COMMANDS {
            return (reject(self, "collab.session_command_limit"), false);
        }
        let decision = match self.apply(author, &request, now_ms) {
            Ok(accepted) => Decision::Accepted(Arc::new(accepted)),
            Err(rejected) => Decision::Rejected(Arc::new(rejected)),
        };
        self.receipts.insert(
            key,
            Receipt {
                digest,
                decision: decision.clone(),
            },
        );
        (decision, false)
    }

    #[allow(clippy::result_large_err)]
    fn apply(&mut self, author: &Id, request: &Request, now_ms: u64) -> Result<Accepted, Rejected> {
        let revision = self.editor.revision();
        let base = request.base_revision.0;
        let intent = &request.intent;
        let reject =
            |host: &Self, code| host.rejection(Some(request), code, BTreeSet::new(), None, None);
        if !intent.valid_shape() {
            return Err(reject(self, "collab.invalid_message"));
        }
        if !(self.initial_revision..=revision).contains(&base) {
            return Err(reject(self, "collab.incompatible_revision"));
        }
        if revision >= u64::from(u32::MAX) - 1
            || self.editor.identity_serial() >= u64::from(u32::MAX) - 16_384
        {
            return Err(reject(self, "collab.session_command_limit"));
        }
        let (mut scope, leases, inverse) = match intent {
            Intent::UndoSelection { revision } => {
                let (scope, operation) = self.selective_inverse(author, request, revision.0)?;
                (scope, BTreeSet::new(), Some(operation))
            }
            _ => {
                let (scope, leases) = intent_scope(intent, &self.editor);
                (scope, leases, None)
            }
        };
        if let Some(change) = self.changes.iter().rev().find(|change| {
            if change.revision <= base || matches!(intent, Intent::Move { .. }) {
                return false;
            }
            scope.whole_project
                || change.scope.whole_project
                || !scope.entities.is_disjoint(&change.scope.entities)
        }) {
            let entities = if change.scope.whole_project {
                scope.entities
            } else if scope.whole_project {
                change.scope.entities.clone()
            } else {
                scope
                    .entities
                    .intersection(&change.scope.entities)
                    .cloned()
                    .collect()
            };
            return Err(self.rejection(
                Some(request),
                "collab.conflict",
                entities,
                Some(&change.author),
                Some(change.revision),
            ));
        }
        if matches!(intent, Intent::Runtime { .. } | Intent::Undo | Intent::Redo)
            && base != revision
        {
            return Err(self.rejection(
                Some(request),
                "collab.conflict",
                scope.entities,
                self.changes.last().map(|c| &c.author),
                Some(revision),
            ));
        }
        if let Some(owner) = match intent {
            Intent::Undo if self.undo_authors.last() != Some(author) => {
                Some(self.undo_authors.last())
            }
            Intent::Redo if self.redo_authors.last() != Some(author) => {
                Some(self.redo_authors.last())
            }
            _ => None,
        } {
            return Err(self.rejection(
                Some(request),
                "collab.history_owned",
                BTreeSet::new(),
                owner,
                self.changes.last().map(|c| c.revision),
            ));
        }
        for device in &leases {
            let active = self
                .leases
                .get(device)
                .filter(|(_, deadline)| *deadline > now_ms);
            if active.is_none_or(|(holder, _)| holder != author) {
                return Err(self.rejection(
                    Some(request),
                    "collab.lease_held",
                    BTreeSet::from([device.clone()]),
                    active.map(|(holder, _)| holder),
                    None,
                ));
            }
        }
        if let Intent::Annotate { annotation } = intent
            && !self
                .editor
                .project()
                .annotations
                .iter()
                .any(|old| old.id == annotation.id)
        {
            return Err(self.rejection(
                Some(request),
                "collab.conflict",
                BTreeSet::from([annotation.id.clone()]),
                None,
                None,
            ));
        }
        let inverse_positions = match intent {
            Intent::Move { .. } | Intent::Align { .. } => self.original_positions(&scope),
            _ => None,
        };
        let outcome = inverse
            .as_ref()
            .unwrap_or(intent)
            .apply(&mut self.editor)
            .map_err(|error| {
                let mut entities = scope.entities.clone();
                if let Some(id) = error.target.and_then(|target| Id::new(target).ok()) {
                    entities.insert(id);
                }
                let code = if error.code == "resource.limit_exceeded" {
                    "collab.message_too_large"
                } else {
                    "collab.conflict"
                };
                self.rejection(Some(request), code, entities, None, None)
            })?;
        for device in leases {
            self.renew(author, device, now_ms);
        }
        if self.editor.revision() != revision {
            self.record_history(intent, author);
            scope.entities.extend(outcome.created.iter().cloned());
            self.changes.push(Change {
                revision: self.editor.revision(),
                author: author.clone(),
                scope,
                inverse_positions,
            });
        }
        Ok(Accepted {
            request: request.clone(),
            author: author.clone(),
            revision: Decimal(self.editor.revision()),
            editor_serial: Decimal(self.editor.identity_serial()),
            project_sha256: project_digest(self.editor.project())
                .expect("validated project serializes"),
            outcome,
        })
    }

    fn original_positions(&self, scope: &EditScope) -> Option<Vec<Position>> {
        scope
            .entities
            .iter()
            .map(|id| {
                self.editor
                    .project()
                    .layout
                    .devices
                    .iter()
                    .find(|p| p.device_id == *id)
                    .cloned()
            })
            .collect()
    }

    #[allow(clippy::result_large_err)]
    fn selective_inverse(
        &self,
        author: &Id,
        request: &Request,
        revision: u64,
    ) -> Result<(EditScope, Intent), Rejected> {
        let Some(change) = self
            .changes
            .iter()
            .find(|change| change.revision == revision && revision <= request.base_revision.0)
        else {
            return Err(self.rejection(
                Some(request),
                "collab.history_unsupported",
                BTreeSet::new(),
                None,
                None,
            ));
        };
        let reject = |code, conflict: &Change| {
            self.rejection(
                Some(request),
                code,
                change.scope.entities.clone(),
                Some(&conflict.author),
                Some(conflict.revision),
            )
        };
        if &change.author != author {
            return Err(reject("collab.history_owned", change));
        }
        let Some(positions) = &change.inverse_positions else {
            return Err(reject("collab.history_unsupported", change));
        };
        if let Some(later) = self.changes.iter().rev().find(|later| {
            later.revision > revision
                && (later.scope.whole_project
                    || !change.scope.entities.is_disjoint(&later.scope.entities))
        }) {
            return Err(reject("collab.conflict", later));
        }
        Ok((
            change.scope.clone(),
            Intent::Move {
                positions: positions.clone(),
            },
        ))
    }

    fn record_history(&mut self, intent: &Intent, author: &Id) {
        match intent {
            Intent::Undo => {
                self.undo_authors.pop();
                self.redo_authors.push(author.clone());
            }
            Intent::Redo => {
                self.redo_authors.pop();
                self.undo_authors.push(author.clone());
            }
            _ => {
                if self.undo_authors.len() == HISTORY_DEPTH {
                    self.undo_authors.remove(0);
                }
                self.undo_authors.push(author.clone());
                self.redo_authors.clear();
            }
        }
    }

    fn rejection(
        &self,
        request: Option<&Request>,
        code: &str,
        entities: BTreeSet<Id>,
        author: Option<&Id>,
        conflicting_revision: Option<u64>,
    ) -> Rejected {
        Rejected {
            command_id: request.map(|request| request.command_id.clone()),
            code: code.into(),
            revision: Decimal(self.editor.revision()),
            entities,
            author: author.cloned(),
            conflicting_revision: conflicting_revision.map(Decimal),
        }
    }
}
fn participant_id(serial: u64) -> Id {
    Id::new(format!("poste-{serial}")).expect("valid participant identifier")
}

fn valid_pseudonym(pseudonym: &str) -> bool {
    !pseudonym.trim().is_empty()
        && pseudonym.chars().count() <= 32
        && !pseudonym.chars().any(char::is_control)
}

fn intent_scope(intent: &Intent, editor: &Editor) -> (EditScope, BTreeSet<Id>) {
    match intent {
        Intent::Configure { device, .. } => {
            let edit = intent.edit().expect("configuration");
            (
                editor.edit_scope(&edit),
                BTreeSet::from([device.id.clone()]),
            )
        }
        Intent::Runtime { devices, .. } => {
            let mut scope = EditScope::default();
            let mut leases = BTreeSet::new();
            for device in devices {
                scope.entities.extend(
                    editor
                        .edit_scope(&Edit::Disconnect(device.device.clone()))
                        .entities,
                );
                leases.insert(device.device.clone());
            }
            (scope, leases)
        }
        Intent::Undo | Intent::Redo | Intent::UndoSelection { .. } => (
            EditScope {
                whole_project: true,
                ..EditScope::default()
            },
            BTreeSet::new(),
        ),
        _ => (
            editor.edit_scope(&intent.edit().expect("topology intent")),
            BTreeSet::new(),
        ),
    }
}

pub struct Replica {
    editor: Editor,
}

impl Replica {
    pub fn new(snapshot: &Snapshot) -> Result<Self, Diagnostic> {
        Ok(Self {
            editor: snapshot.editor()?,
        })
    }

    pub fn editor(&self) -> &Editor {
        &self.editor
    }

    pub fn into_editor(self) -> Editor {
        self.editor
    }

    pub fn synchronize(&mut self, snapshot: &Snapshot) -> Result<(), Diagnostic> {
        if snapshot.project.project_id != self.editor.project().project_id
            || snapshot.revision.0 < self.editor.revision()
        {
            return Err(Diagnostic::new("collab.desync", "project"));
        }
        self.editor = snapshot.editor()?;
        Ok(())
    }

    /// An undo/redo received by a late joiner may refer to earlier history.
    /// The host accompanies it with an authoritative snapshot.
    pub fn apply(&mut self, accepted: &Accepted) -> Result<(), Diagnostic> {
        Self::apply_to(&mut self.editor, accepted)
    }

    pub fn apply_to(editor: &mut Editor, accepted: &Accepted) -> Result<(), Diagnostic> {
        let desync = || Diagnostic::new("collab.desync", accepted.request.command_id.as_str());
        let revision = editor.revision();
        if accepted.revision.0 < revision {
            return Ok(());
        }
        if accepted.revision.0 == revision {
            if accepted.project_sha256 == project_digest(editor.project())?
                && accepted.editor_serial.0 == editor.identity_serial()
            {
                return Ok(());
            }
            return Err(desync());
        }
        if accepted.revision.0 != revision + 1
            || accepted.request.intent.requires_history_snapshot()
        {
            return Err(desync());
        }
        let mut candidate =
            Editor::replica(editor.project().clone(), revision, editor.identity_serial())?;
        let outcome = accepted
            .request
            .intent
            .apply(&mut candidate)
            .map_err(|_| desync())?;
        if outcome != accepted.outcome
            || candidate.revision() != accepted.revision.0
            || candidate.identity_serial() != accepted.editor_serial.0
            || project_digest(candidate.project())? != accepted.project_sha256
        {
            return Err(desync());
        }
        candidate.mark_unsaved();
        *editor = candidate;
        Ok(())
    }
}
