use crate::classroom::{MissionSubmission, Projection, SubmissionReceipt};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sns_model::*;
use sns_topology::{Alignment, Edit, EditResult, Editor};
use std::collections::{BTreeMap, BTreeSet};

pub const VERSION: u32 = 2;
pub const MAX_FRAME_BYTES: usize = 128 * 1024;
pub const MAX_SNAPSHOT_BYTES: usize = MAX_PROJECT_DOCUMENT_BYTES + 512;
pub const MAX_PARTICIPANTS: usize = 8;
pub const QUEUE_CAPACITY: usize = 32;
pub const LEASE_MS: u64 = 120_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub protocol_version: u32,
    #[serde(flatten)]
    pub message: Message,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "payload",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Message {
    Join(Join),
    Follow(Join),
    Intent(Request),
    Accepted(Box<Accepted>),
    Rejected(Rejected),
    Snapshot(Box<Snapshot>),
    LeaseRequest(LeaseRequest),
    LeaseState(LeaseState),
    Projection(Projection),
    Report(MissionSubmission),
    ReportReceipt(SubmissionReceipt),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Join {
    pub project_schema_version: u32,
    pub semantic_profile: String,
    pub pseudonym: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub command_id: Id,
    pub base_revision: Decimal,
    pub intent: Intent,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Intent {
    AddDevice {
        kind: DeviceKind,
        label: Option<String>,
        x: f32,
        y: f32,
    },
    Move {
        positions: Vec<Position>,
    },
    Align {
        selection: BTreeSet<Id>,
        alignment: Alignment,
    },
    Duplicate {
        selection: BTreeSet<Id>,
        dx: f32,
        dy: f32,
    },
    Configure {
        device: Box<Device>,
        lan: LanConfig,
    },
    ConfigureSwitching {
        configuration: SwitchingConfig,
    },
    Connect {
        a: Id,
        b: Id,
    },
    ResizeInterfaces {
        device: Id,
        count: u8,
    },
    SwapInterfaces {
        device: Id,
        a: Id,
        b: Id,
    },
    Delete {
        selection: BTreeSet<Id>,
    },
    Disconnect {
        device: Id,
    },
    Annotate {
        annotation: Annotation,
    },
    AddAnnotation {
        text: String,
        x: f32,
        y: f32,
        kind: AnnotationKind,
    },
    SetSymbol {
        device: Id,
        symbol: Option<DeviceSymbol>,
    },
    Runtime {
        devices: Vec<RuntimeDevice>,
        project_schema_version: u32,
        semantic_profile: String,
    },
    Undo,
    Redo,
    UndoSelection {
        revision: Decimal,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeDevice {
    pub device: Id,
    pub applications: Vec<Application>,
    pub files: Vec<VirtualFile>,
    pub gateway: Option<Box<GatewayConfig>>,
    pub firewall: Option<Box<FirewallConfig>>,
    pub presentation: Option<RuntimePresentation>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimePresentation {
    pub symbol: Option<DeviceSymbol>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome {
    pub created: BTreeSet<Id>,
    pub identities: BTreeMap<Id, Id>,
    pub omitted_links: Vec<Id>,
}

impl From<EditResult> for Outcome {
    fn from(result: EditResult) -> Self {
        Self {
            created: result.created,
            identities: result.identities,
            omitted_links: result.omitted_links,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Accepted {
    pub request: Request,
    pub author: Id,
    pub revision: Decimal,
    pub editor_serial: Decimal,
    pub project_sha256: String,
    pub outcome: Outcome,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rejected {
    pub command_id: Option<Id>,
    pub code: String,
    pub revision: Decimal,
    pub entities: BTreeSet<Id>,
    pub author: Option<Id>,
    pub conflicting_revision: Option<Decimal>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub project: Project,
    pub revision: Decimal,
    pub editor_serial: Decimal,
    pub project_sha256: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeaseAction {
    Acquire,
    Release,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeaseRequest {
    pub device: Id,
    pub action: LeaseAction,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeaseState {
    pub device: Id,
    pub owner: Option<Id>,
    pub expires_at_ms: Option<Decimal>,
}

pub(crate) fn canonical_bytes(value: &impl Serialize) -> Result<Vec<u8>, Diagnostic> {
    serde_json::to_value(value)
        .and_then(|value| serde_json::to_vec(&value))
        .map_err(|_| Diagnostic::new("collab.invalid_message", "session"))
}

pub fn project_digest(project: &Project) -> Result<String, Diagnostic> {
    Ok(format!("{:x}", Sha256::digest(canonical_bytes(project)?)))
}

impl Envelope {
    pub fn new(message: Message) -> Self {
        Self {
            protocol_version: VERSION,
            message,
        }
    }

    pub fn encode(&self, max_bytes: usize) -> Result<Vec<u8>, Diagnostic> {
        let bytes = canonical_bytes(self)?;
        if bytes.len() > max_bytes {
            return Err(Diagnostic::new("collab.message_too_large", "session"));
        }
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8], max_bytes: usize) -> Result<Self, Diagnostic> {
        Self::decode_version(bytes, max_bytes, VERSION)
    }

    pub fn decode_version(
        bytes: &[u8],
        max_bytes: usize,
        version: u32,
    ) -> Result<Self, Diagnostic> {
        if bytes.len() > max_bytes {
            return Err(Diagnostic::new("collab.message_too_large", "session"));
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Header {
            protocol_version: u32,
            #[serde(rename = "type")]
            message_type: String,
            payload: serde_json::Value,
        }
        let bad = |_| Diagnostic::new("collab.invalid_message", "session");
        let parsed: Header = serde_json::from_slice(bytes).map_err(bad)?;
        if parsed.protocol_version != version {
            return Err(Diagnostic::new(
                "collab.incompatible_version",
                "protocol_version",
            ));
        }
        let message = serde_json::from_value(serde_json::json!({
            "type": parsed.message_type,
            "payload": parsed.payload,
        }))
        .map_err(bad)?;
        Ok(Self {
            protocol_version: version,
            message,
        })
    }
}

impl Intent {
    pub fn requires_history_snapshot(&self) -> bool {
        matches!(self, Self::Undo | Self::Redo | Self::UndoSelection { .. })
    }

    pub(crate) fn valid_shape(&self) -> bool {
        let position = |x: f32, y: f32| {
            [x, y]
                .iter()
                .all(|v| v.is_finite() && v.abs() <= 1_000_000.)
        };
        let selected = |ids: &BTreeSet<Id>| (1..=5120).contains(&ids.len());
        match self {
            Self::AddDevice { label, x, y, .. } => {
                position(*x, *y) && label.as_ref().is_none_or(|s| s.chars().count() <= 4096)
            }
            Self::Move { positions } => {
                (1..=1024).contains(&positions.len())
                    && positions.iter().all(|p| position(p.x, p.y))
            }
            Self::Align { selection, .. } | Self::Delete { selection } => selected(selection),
            Self::Duplicate { selection, dx, dy } => selected(selection) && position(*dx, *dy),
            Self::ResizeInterfaces { count, .. } => (2..=32).contains(count),
            Self::AddAnnotation { text, x, y, .. } => {
                text.chars().count() <= 4096 && position(*x, *y)
            }
            Self::Runtime {
                devices,
                project_schema_version,
                semantic_profile,
            } => {
                (1..=J9_EXTENDED_PROJECT_VERSION).contains(project_schema_version)
                    && (1..=128).contains(&semantic_profile.len())
                    && (1..=1024).contains(&devices.len())
                    && devices
                        .iter()
                        .map(|device| &device.device)
                        .collect::<BTreeSet<_>>()
                        .len()
                        == devices.len()
                    && devices.iter().all(|device| {
                        device.applications.len() <= 1024 && device.files.len() <= 1024
                    })
            }
            _ => true,
        }
    }

    pub(crate) fn edit(&self) -> Option<Edit> {
        Some(match self.clone() {
            Self::AddDevice {
                kind,
                label: Some(name),
                x,
                y,
            } => Edit::AddNamed { kind, name, x, y },
            Self::AddDevice {
                kind,
                label: None,
                x,
                y,
            } => Edit::Add { kind, x, y },
            Self::Move { positions } => Edit::Move(positions),
            Self::Align {
                selection,
                alignment,
            } => Edit::Align {
                selection,
                alignment,
            },
            Self::Duplicate { selection, dx, dy } => Edit::Duplicate { selection, dx, dy },
            Self::Configure { device, lan } => Edit::Configure(device, lan),
            Self::ConfigureSwitching { configuration } => Edit::ConfigureSwitching(configuration),
            Self::Connect { a, b } => Edit::Connect { a, b },
            Self::ResizeInterfaces { device, count } => Edit::ResizeInterfaces {
                device,
                count: count.into(),
            },
            Self::SwapInterfaces { device, a, b } => Edit::SwapInterfaces { device, a, b },
            Self::Delete { selection } => Edit::Delete(selection),
            Self::Disconnect { device } => Edit::Disconnect(device),
            Self::Annotate { annotation } => Edit::Annotate(annotation),
            Self::AddAnnotation { text, x, y, kind } => Edit::AddAnnotation { text, x, y, kind },
            Self::SetSymbol { device, symbol } => Edit::SetSymbol { device, symbol },
            Self::Runtime { .. } | Self::Undo | Self::Redo | Self::UndoSelection { .. } => {
                return None;
            }
        })
    }

    pub(crate) fn apply(&self, editor: &mut Editor) -> Result<Outcome, Diagnostic> {
        match self {
            Self::UndoSelection { .. } => {
                Err(Diagnostic::new("collab.history_unsupported", "session"))
            }
            Self::Runtime {
                devices,
                project_schema_version,
                semantic_profile,
            } => {
                let mut source = editor.project().clone();
                if *project_schema_version >= source.schema_version {
                    source.schema_version = *project_schema_version;
                    source.semantic_profile.clone_from(semantic_profile);
                }
                let mut changed_symbols = BTreeSet::new();
                for update in devices {
                    let device = source
                        .devices
                        .iter_mut()
                        .find(|d| d.id == update.device)
                        .ok_or_else(|| {
                            Diagnostic::new("collab.conflict", update.device.as_str())
                        })?;
                    device.applications.clone_from(&update.applications);
                    device.files.clone_from(&update.files);
                    device.network.gateway.clone_from(&update.gateway);
                    device.network.firewall.clone_from(&update.firewall);
                    if let Some(presentation) = &update.presentation {
                        source = source.with_symbol(&update.device, presentation.symbol)?;
                        changed_symbols.insert(update.device.clone());
                    }
                }
                editor.accept_runtime_bounded(source, &changed_symbols)?;
                Ok(Outcome::default())
            }
            Self::Undo => {
                editor.undo();
                Ok(Outcome::default())
            }
            Self::Redo => {
                editor.redo();
                Ok(Outcome::default())
            }
            _ => editor
                .apply_bounded(editor.revision(), self.edit().expect("topology intent"))
                .map(Outcome::from),
        }
    }
}

impl TryFrom<Edit> for Intent {
    type Error = Diagnostic;

    fn try_from(edit: Edit) -> Result<Self, Self::Error> {
        Ok(match edit {
            Edit::Add { kind, x, y } => Self::AddDevice {
                kind,
                label: None,
                x,
                y,
            },
            Edit::AddNamed { kind, name, x, y } => Self::AddDevice {
                kind,
                label: Some(name),
                x,
                y,
            },
            Edit::Move(positions) => Self::Move { positions },
            Edit::Align {
                selection,
                alignment,
            } => Self::Align {
                selection,
                alignment,
            },
            Edit::Duplicate { selection, dx, dy } => Self::Duplicate { selection, dx, dy },
            Edit::Configure(device, lan) => Self::Configure { device, lan },
            Edit::ConfigureSwitching(configuration) => Self::ConfigureSwitching { configuration },
            Edit::Connect { a, b } => Self::Connect { a, b },
            Edit::ResizeInterfaces { device, count } => Self::ResizeInterfaces {
                device,
                count: u8::try_from(count)
                    .map_err(|_| Diagnostic::new("collab.invalid_message", "ports"))?,
            },
            Edit::SwapInterfaces { device, a, b } => Self::SwapInterfaces { device, a, b },
            Edit::Delete(selection) => Self::Delete { selection },
            Edit::Disconnect(device) => Self::Disconnect { device },
            Edit::Annotate(annotation) => Self::Annotate { annotation },
            Edit::AddAnnotation { text, x, y, kind } => Self::AddAnnotation { text, x, y, kind },
            Edit::SetSymbol { device, symbol } => Self::SetSymbol { device, symbol },
            Edit::StoreExtension { .. } | Edit::RemoveExtension(_) => {
                return Err(Diagnostic::new("collab.unsupported_edit", "session"));
            }
        })
    }
}

impl Snapshot {
    pub(crate) fn new(editor: &Editor) -> Result<Self, Diagnostic> {
        Ok(Self {
            project: editor.project().clone(),
            revision: Decimal(editor.revision()),
            editor_serial: Decimal(editor.identity_serial()),
            project_sha256: project_digest(editor.project())?,
        })
    }

    pub fn editor(&self) -> Result<Editor, Diagnostic> {
        if canonical_bytes(&self.project)?.len() > MAX_PROJECT_DOCUMENT_BYTES {
            return Err(Diagnostic::new("collab.message_too_large", "project"));
        }
        let editor = Editor::replica(self.project.clone(), self.revision.0, self.editor_serial.0)?;
        if project_digest(editor.project())? != self.project_sha256 {
            return Err(Diagnostic::new("collab.desync", "project"));
        }
        Ok(editor)
    }
}
