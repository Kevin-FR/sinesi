//! Explicit runtime files; reading, reconstruction and writing stay off the UI thread.
use super::*;
use std::sync::mpsc;
#[derive(Default)]
pub(super) struct RuntimeUi {
    pub open: bool,
    pub preserve_manual_loss: bool,
    receiver: Option<mpsc::Receiver<Result<Outcome, String>>>,
    loaded: bool,
    generation_floor: u64,
    pub(super) saved: bool,
}
enum Outcome {
    Loaded(Box<sns_engine::Engine>),
}
impl RuntimeUi {
    fn start(
        &mut self,
        work: impl FnOnce() -> Result<Outcome, String> + Send + 'static,
    ) -> Result<(), String> {
        if self.receiver.is_some() {
            return Err("state.pending_commands".into());
        }
        let (tx, rx) = mpsc::sync_channel(1);
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::Builder::new()
            .name("sinesi-runtime-file".into())
            .spawn(move || {
                let _ = tx.send(work());
            })
            .map_err(|e| e.to_string())?;
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            let _ = tx.send(work());
        });
        self.receiver = Some(rx);
        self.saved = false;
        Ok(())
    }
}
impl Workbench {
    pub fn runtime_busy(&self) -> bool {
        self.runtime_ui.receiver.is_some() || self.runtime_export_busy()
    }
    /// Explicit replacement API: UI callers request unsaved-change confirmation before this operation.
    pub fn begin_checkpoint_restore(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        if self.import_ui.receiver.is_some()
            || self.document_load.is_some()
            || self.project_save_busy()
            || self.runtime_busy()
        {
            return Err("state.pending_commands".into());
        }
        self.runtime_ui.start(move || {
            sns_engine::Checkpoint::from_bytes(&bytes)
                .and_then(|p| p.restore())
                .map(|e| Outcome::Loaded(Box::new(e)))
                .map_err(|e| e.to_string())
        })
    }
    pub fn begin_recording_replay(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        if self.import_ui.receiver.is_some()
            || self.document_load.is_some()
            || self.project_save_busy()
            || self.runtime_busy()
        {
            return Err("state.pending_commands".into());
        }
        self.runtime_ui.start(move || {
            sns_engine::Recording::from_bytes(&bytes)
                .and_then(|r| r.replay())
                .map(|e| Outcome::Loaded(Box::new(e)))
                .map_err(|e| e.to_string())
        })
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn begin_runtime_file(
        &mut self,
        path: PathBuf,
        action: Replacement,
    ) -> Result<(), String> {
        if self.import_ui.receiver.is_some() || self.runtime_busy() {
            return Err("state.pending_commands".into());
        }
        let wait_factor = self.launch_wait_factor;
        self.runtime_ui.start(move || {
            let bytes = sns_project::read_runtime_document(&path).map_err(|e| e.to_string())?;
            prepare_runtime(&bytes, action, wait_factor)
        })
    }
    #[cfg(target_arch = "wasm32")]
    pub(super) fn begin_runtime_bytes(
        &mut self,
        bytes: Vec<u8>,
        action: Replacement,
    ) -> Result<(), String> {
        if self.import_ui.receiver.is_some() || self.runtime_busy() {
            return Err("state.pending_commands".into());
        }
        let wait_factor = self.launch_wait_factor;
        self.runtime_ui
            .start(move || prepare_runtime(&bytes, action, wait_factor))
    }
    pub(super) fn poll_runtime(&mut self, ctx: &egui::Context) {
        let outcome = self
            .runtime_ui
            .receiver
            .as_ref()
            .and_then(|r| match r.try_recv() {
                Ok(v) => Some(v),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(_) => Some(Err("runtime.worker_failed".into())),
            });
        if let Some(result) = outcome {
            self.runtime_ui.receiver = None;
            match result {
                Err(e) => {
                    self.journal.record(TechnicalEvent::RuntimeFileFailed);
                    self.error = Some(e);
                }
                Ok(Outcome::Loaded(mut engine)) => {
                    if engine.state() == RunState::Running
                        && let Err(e) = engine.pump(0, None)
                    {
                        self.error = Some(e.to_string());
                        return;
                    }
                    self.runtime_ui.generation_floor = self
                        .runtime_ui
                        .generation_floor
                        .max(self.worker.view.generation);
                    if let Err(e) = engine.renew_generation_after(self.runtime_ui.generation_floor)
                    {
                        self.error = Some(e.to_string());
                        return;
                    }
                    let preserve_manual_loss = engine.network().manual_loss;
                    let prepared = Editor::new(engine.project().clone())
                        .map_err(|e| e.to_string())
                        .and_then(|mut editor| {
                            editor.mark_unsaved();
                            let worker = Worker::from_engine(*engine)?;
                            Ok((editor, worker))
                        });
                    match prepared {
                        Err(e) => self.error = Some(e),
                        Ok((editor, worker)) => {
                            #[cfg(target_arch = "wasm32")]
                            self.discard_browser_recovery();
                            #[cfg(not(target_arch = "wasm32"))]
                            self.close_collaboration_for_replacement();
                            self.runtime_ui.generation_floor = worker.view.generation;
                            self.editor = editor;
                            self.extensions = Default::default();
                            self.session_ui.can_save = true;
                            self.duplicate_omitted = 0;
                            self.worker = worker;
                            self.synced_revision = self.worker.view.revision;
                            self.desktop = Default::default();
                            self.conditions_ui = Default::default();
                            self.routing_ui = Default::default();
                            self.security_ui = Default::default();
                            self.traffic = Default::default();
                            self.import_ui.report = None;
                            self.import_ui.open = false;
                            self.mode = Mode::Simulation;
                            self.page = Page::Topology;
                            self.selected.clear();
                            self.draft = None;
                            self.annotations = Default::default();
                            self.cable = None;
                            self.cabling = false;
                            self.event_index = None;
                            self.filter.clear();
                            self.path = None;
                            self.fit = true;
                            self.observed_trace = 0;
                            self.story_review = None;
                            self.active_links.clear();
                            self.manual_loss = preserve_manual_loss;
                            self.runtime_ui.preserve_manual_loss = preserve_manual_loss;
                            self.worker.submit(Job::Speed(self.speed));
                            self.error = None;
                            self.runtime_ui.loaded = true;
                            self.runtime_ui.open = true;
                        }
                    }
                }
            }
        }
        if self.runtime_busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(20));
        }
    }
    pub(super) fn runtime_window(&mut self, ctx: &egui::Context) {
        if !self.runtime_ui.open {
            return;
        }
        let l = self.language;
        let mut open = true;
        let mut close = false;
        let mut replace = None;
        let mut export = None;
        egui::Window::new(l.text("runtime_menu"))
            .id(egui::Id::unique("runtime-files"))
            .default_width(640.)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(l.text("runtime_offline"));
                if ui.button(l.text("link_conditions_menu")).clicked() {
                    self.open_link_conditions(None);
                    close = true;
                }
                for (key, action) in [
                    ("runtime_load_scenario", Replacement::LoadScenario),
                    ("runtime_restore", Replacement::RestoreCheckpoint),
                    ("runtime_replay", Replacement::ReplayRecording),
                ] {
                    if ui.button(l.text(key)).clicked() {
                        replace = Some(action);
                    }
                }
                ui.separator();
                for (key, checkpoint) in [
                    ("runtime_save_checkpoint", true),
                    ("runtime_save_recording", false),
                ] {
                    if ui
                        .add_enabled(
                            self.mode == Mode::Simulation,
                            egui::Button::new(l.text(key)),
                        )
                        .clicked()
                    {
                        export = Some(checkpoint);
                    }
                }
                ui.separator();
                if ui
                    .add_enabled(
                        !self.document_export_busy(),
                        egui::Button::new(l.text("diagnostic_export")),
                    )
                    .clicked()
                {
                    self.choose_diagnostic_export();
                }
                if self.export_ui.diagnostic_saved {
                    ui.label(l.text("diagnostic_saved"));
                }
                if self.runtime_ui.loaded {
                    ui.label(l.text("runtime_loaded"));
                }
                if self.runtime_ui.saved {
                    ui.label(l.text("runtime_saved"));
                }
                if ui.button(l.text("close_view")).clicked() {
                    close = true;
                }
            });
        self.runtime_ui.open = open && !close;
        if let Some(action) = replace {
            self.replace(action);
        }
        if let Some(checkpoint) = export {
            self.choose_file_export(file_export::FileExport::Runtime(checkpoint));
        }
    }
}

fn prepare_runtime(
    bytes: &[u8],
    action: Replacement,
    wait_factor: WaitFactor,
) -> Result<Outcome, String> {
    let engine = match action {
        Replacement::LoadScenario => {
            let scenario = sns_project::parse_scenario(bytes).map_err(|error| error.to_string())?;
            sns_engine::Engine::new_with_wait_factor(
                scenario,
                None,
                sns_engine::Limits::default(),
                wait_factor,
            )
        }
        Replacement::RestoreCheckpoint => {
            sns_engine::Checkpoint::from_bytes(bytes).and_then(|checkpoint| checkpoint.restore())
        }
        Replacement::ReplayRecording => {
            sns_engine::Recording::from_bytes(bytes).and_then(|recording| recording.replay())
        }
        _ => return Err("checkpoint.incompatible".into()),
    }
    .map_err(|error| error.to_string())?;
    Ok(Outcome::Loaded(Box::new(engine)))
}
