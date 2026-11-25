//! Transaction footprints used by the local session sequencer.
use super::*;

#[derive(Clone, Debug, Default)]
pub struct EditScope {
    pub entities: BTreeSet<Id>,
    pub whole_project: bool,
}

impl Editor {
    pub fn apply_bounded(&mut self, revision: u64, edit: Edit) -> Result<EditResult, Diagnostic> {
        self.apply_checked(revision, edit, check_document_size)
    }

    pub fn accept_runtime_bounded(
        &mut self,
        project: Project,
        presentation_devices: &BTreeSet<Id>,
    ) -> Result<(), Diagnostic> {
        self.accept_runtime_checked(project, presentation_devices, check_document_size)
    }

    pub fn identity_serial(&self) -> u64 {
        self.serial
    }

    /// Joiners resume the allocation sequence that belongs to the host.
    pub fn replica(project: Project, revision: u64, serial: u64) -> Result<Self, Diagnostic> {
        if revision > u64::from(u32::MAX) || serial > u64::from(u32::MAX) {
            return Err(Diagnostic::new(
                "resource.limit_exceeded",
                "editor_revision",
            ));
        }
        let mut editor = Self::new(project)?;
        editor.revision = revision;
        editor.serial = serial;
        Ok(editor)
    }

    pub fn edit_scope(&self, edit: &Edit) -> EditScope {
        let mut scope = EditScope::default();
        let mut equipment = BTreeSet::new();
        match edit {
            Edit::StoreExtension { .. }
            | Edit::RemoveExtension(_)
            | Edit::ConfigureSwitching(_) => scope.whole_project = true,
            Edit::Move(positions) => scope
                .entities
                .extend(positions.iter().map(|p| p.device_id.clone())),
            Edit::Align { selection, .. } => scope.entities.extend(selection.iter().cloned()),
            Edit::Duplicate { selection, .. } | Edit::Delete(selection) => {
                scope.entities.extend(selection.iter().cloned());
                equipment.extend(selection.iter().cloned());
            }
            Edit::SetSymbol { device, .. } => {
                scope.entities.insert(device.clone());
            }
            Edit::Connect { a, b } => {
                for port in [a, b] {
                    scope.entities.insert(port.clone());
                    if let Some(owner) = self.project.device_for_interface(port) {
                        scope.entities.insert(owner.id.clone());
                    }
                }
            }
            Edit::ResizeInterfaces { device, .. }
            | Edit::SwapInterfaces { device, .. }
            | Edit::Disconnect(device) => {
                equipment.insert(device.clone());
            }
            Edit::Configure(device, _) => {
                equipment.insert(device.id.clone());
            }
            Edit::Annotate(annotation) => {
                scope.entities.insert(annotation.id.clone());
            }
            Edit::Add { .. } | Edit::AddNamed { .. } | Edit::AddAnnotation { .. } => {}
        }
        for device in equipment {
            scope.entities.insert(device.clone());
            if let Some(host) = self.project.device(&device) {
                for port in &host.interfaces {
                    scope.entities.insert(port.id.clone());
                    scope.entities.extend(
                        self.project
                            .links
                            .iter()
                            .filter(|link| link.endpoints.contains(&port.id))
                            .map(|link| link.id.clone()),
                    );
                }
            }
        }
        scope
    }
}

fn check_document_size(project: &Project) -> Result<(), Diagnostic> {
    if serde_json::to_vec(project).is_ok_and(|bytes| bytes.len() <= MAX_PROJECT_DOCUMENT_BYTES) {
        return Ok(());
    }
    Err(Diagnostic::new("resource.limit_exceeded", "project"))
}
