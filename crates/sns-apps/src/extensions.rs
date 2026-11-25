//! Adapter from compiled extension results to the simulated host.
use super::*;
use sns_extension_host::{Manifest, Program};

pub(super) fn manifest(project: &Project, id: &str) -> Result<Manifest, Diagnostic> {
    let extension = project
        .extensions
        .iter()
        .find(|e| e.id.as_str() == id)
        .ok_or_else(|| diag("project.invalid_reference", id))?;
    Manifest::read(project, extension)
}

impl Host {
    pub(super) fn invoke(
        &mut self,
        device: &Id,
        application: &Id,
        flow: &Id,
        input: &[u8],
        out: &mut Output,
    ) -> Option<Vec<u8>> {
        let state = self.apps.get_mut(application)?;
        let program = state.extension.as_ref()?;
        match program.run(input, |path| self.files.read(path).ok()) {
            Ok(result) => {
                for text in result.events {
                    fact(
                        out,
                        device,
                        flow,
                        "extension.event",
                        json!({
                            "application": application, "text": text,
                        }),
                    );
                }
                Some(result.bytes)
            }
            Err(code) => {
                self.stop(device, application, flow, code, out);
                None
            }
        }
    }
    /// Stops a running extension: its program is dropped and its sockets close.
    pub(super) fn stop(
        &mut self,
        device: &Id,
        application: &Id,
        flow: &Id,
        code: &str,
        out: &mut Output,
    ) {
        let Some(state) = self.apps.get_mut(application) else {
            return;
        };
        state.extension = None;
        state.running = false;
        push(
            state,
            Line::Error {
                diagnostic: diag(code, application.as_str()),
            },
        );
        fact(
            out,
            device,
            flow,
            "extension.stopped",
            json!({
                "application": application, "code": code,
            }),
        );
        socket(
            out,
            device,
            flow,
            SocketCommand::CloseOwner {
                owner: application.clone(),
            },
        );
    }
}

pub(super) fn activate(metadata: &Application, project: &Project) -> Result<Program, Diagnostic> {
    let extension = metadata
        .config
        .get(EXTENSION_CONFIG_KEY)
        .ok_or_else(|| diag("application.invalid_operation", metadata.id.as_str()))?;
    let program = manifest(project, extension)?.compile()?;
    if program.role().software().id() != metadata.kind {
        return Err(diag("extension.invalid_manifest", extension));
    }
    Ok(program)
}
