//! Adapter from compiled extension results to the simulated host.
use super::*;
use sns_extension_host::{Manifest, Program, ResultData};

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
        let result = self.run_program(device, application, None, flow, input, out)?;
        publish_events(out, device, application, flow, result.events);
        Some(result.bytes)
    }

    fn run_program(
        &mut self,
        device: &Id,
        application: &Id,
        session: Option<&Id>,
        flow: &Id,
        input: &[u8],
        out: &mut Output,
    ) -> Option<ResultData> {
        let state = self.apps.get_mut(application)?;
        let program = state.extension.as_ref()?;
        let previous = session
            .and_then(|socket| state.extension_accumulators.get(socket).copied())
            .unwrap_or_default();
        match program.run(
            input,
            previous,
            |path| self.files.read(path).ok(),
            |operation, bytes| {
                crypto::apply(operation, bytes).map_err(|error| {
                    if error.code == "resource.limit_exceeded" {
                        "extension.quota"
                    } else {
                        "extension.transform_failed"
                    }
                })
            },
        ) {
            Ok(result) => Some(result),
            Err(code) => {
                self.stop(device, application, flow, code, out);
                None
            }
        }
    }

    pub(super) fn reply_tcp(
        &mut self,
        net: &Network,
        notice: &SocketNotice,
        bytes: &[u8],
        out: &mut Output,
    ) {
        let SocketNotice {
            device,
            owner,
            socket: origin,
            correlation,
            ..
        } = notice;
        let server_api = self.apps[owner]
            .extension
            .as_ref()
            .is_some_and(Program::uses_server_api);
        if server_api && !net.transport.is_accepted_on(device, owner, origin) {
            return;
        }
        let Some(mut result) =
            self.run_program(device, owner, Some(origin), correlation, bytes, out)
        else {
            return;
        };
        if !server_api {
            // Keep the API 1 trace ordering for existing checkpoints and recordings.
            publish_events(
                out,
                device,
                owner,
                correlation,
                std::mem::take(&mut result.events),
            );
        }
        let destinations = if result.bytes.is_empty() {
            Some(Vec::new())
        } else if result.broadcast {
            net.transport
                .broadcast_destinations(device, owner, result.bytes.len())
        } else {
            (result.bytes.len() <= net.transport.send_room(device, origin))
                .then(|| vec![origin.clone()])
        };
        let Some(destinations) = destinations else {
            self.stop(device, owner, correlation, "extension.quota", out);
            return;
        };
        if let Some(sum) = result.accumulator {
            self.apps
                .get_mut(owner)
                .unwrap()
                .extension_accumulators
                .insert(origin.clone(), sum);
        }
        publish_events(out, device, owner, correlation, result.events);
        if destinations.is_empty() {
            return;
        }
        let data_base64 = STANDARD.encode(result.bytes);
        for destination in destinations {
            socket(
                out,
                device,
                correlation,
                SocketCommand::Send {
                    socket: destination,
                    data_base64: data_base64.clone(),
                },
            );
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
        state.extension_accumulators.clear();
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

fn publish_events(out: &mut Output, device: &Id, application: &Id, flow: &Id, events: Vec<String>) {
    for text in events {
        fact(
            out,
            device,
            flow,
            "extension.event",
            json!({ "application": application, "text": text }),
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
