//! Project selection and atomic persistence outside the render loop.
use super::*;
use std::{sync::mpsc, time::Duration};

#[derive(Clone, Copy)]
struct SaveOrigin {
    epoch: u64,
    revision: u64,
    mode: Mode,
}

enum Outcome {
    #[cfg(not(target_arch = "wasm32"))]
    Chosen(Option<PathBuf>),
    Written(PathBuf),
    #[cfg(target_arch = "wasm32")]
    BrowserWritten,
}

pub(super) struct ProjectSave {
    receiver: mpsc::Receiver<Result<Outcome, String>>,
    origin: SaveOrigin,
    after: Option<Replacement>,
    destination: Option<PathBuf>,
}

impl ProjectSave {
    fn start(
        origin: SaveOrigin,
        after: Option<Replacement>,
        destination: Option<PathBuf>,
        job: impl FnOnce() -> Result<Outcome, String> + Send + 'static,
    ) -> Result<Self, String> {
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("sinesi-project-save".into())
            .spawn(move || {
                let _ = sender.send(job());
            })
            .map_err(|_| "project.io".to_owned())?;
        Ok(Self {
            receiver,
            origin,
            after,
            destination,
        })
    }
}

fn write_project(path: &std::path::Path, project: &Project) -> Result<(), String> {
    sns_project::save_project(path, project).map_err(|error| error.to_string())
}

impl Workbench {
    pub fn project_save_busy(&self) -> bool {
        self.project_save.is_some()
    }

    pub(super) fn project_save_destination_matches(&self, path: &std::path::Path) -> bool {
        self.project_save
            .as_ref()
            .and_then(|save| save.destination.as_ref())
            .is_some_and(|reserved| sns_project::destination::same_destination(reserved, path))
    }

    fn save_origin(&mut self) -> Result<SaveOrigin, String> {
        self.worker.poll();
        self.sync_applications();
        if self.project_save_busy()
            || self.document_load.is_some()
            || self.document_export_busy()
            || self.runtime_busy()
            || self.session_ui.loading
            || self.import_ui.receiver.is_some()
            || self.worker.pending_commands()
        {
            return Err("state.pending_commands".into());
        }
        Ok(SaveOrigin {
            epoch: self.worker.epoch,
            revision: self.editor.revision(),
            mode: self.mode,
        })
    }

    fn save_origin_current(&self, origin: SaveOrigin) -> bool {
        origin.epoch == self.worker.epoch
            && origin.revision == self.editor.revision()
            && origin.mode == self.mode
            && !self.worker.pending_commands()
            && !self.session_ui.loading
            && !self.runtime_busy()
            && self.import_ui.receiver.is_none()
    }

    pub(super) fn save(&mut self, save_as: bool) {
        self.save_then(save_as, None);
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn save_then(&mut self, save_as: bool, after: Option<Replacement>) {
        let origin = match self.save_origin() {
            Ok(origin) => origin,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        let project = self.project().clone();
        let filename = self.language.text("project_filename");
        let (send, receiver) = mpsc::sync_channel(1);
        wasm_bindgen_futures::spawn_local(async move {
            let result = async {
                let bytes =
                    sns_project::encode_project(&project).map_err(|error| error.to_string())?;
                if save_as {
                    host_browser::download(filename, "application/json", &bytes)?;
                } else {
                    host_browser::store(project.project_id.as_str(), &bytes).await?;
                }
                Ok(Outcome::BrowserWritten)
            }
            .await;
            let _ = send.send(result);
        });
        self.project_save = Some(ProjectSave {
            receiver,
            origin,
            after,
            destination: None,
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn save_then(&mut self, save_as: bool, after: Option<Replacement>) {
        #[cfg(not(target_arch = "wasm32"))]
        let save_as = save_as || self.collaboration.copy_required();
        let result = if !save_as && let Some(path) = self.path.clone() {
            self.begin_project_save_to(path).map(|()| {
                self.project_save.as_mut().unwrap().after = after;
            })
        } else {
            let filter = self.language.text("project_file");
            let filename = self.language.text("project_filename");
            self.begin_project_save_with_picker(after, move || {
                pollster::block_on(
                    rfd::AsyncFileDialog::new()
                        .add_filter(filter, document::PROJECT_EXTENSIONS)
                        .set_file_name(filename)
                        .save_file(),
                )
                .map(|file| file.path().to_path_buf())
            })
        };
        if let Err(error) = result {
            self.error = Some(error);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn begin_project_save_with_picker(
        &mut self,
        after: Option<Replacement>,
        pick: impl FnOnce() -> Option<PathBuf> + Send + 'static,
    ) -> Result<(), String> {
        let origin = self.save_origin()?;
        self.project_save = Some(ProjectSave::start(origin, after, None, move || {
            Ok(Outcome::Chosen(pick()))
        })?);
        Ok(())
    }

    /// Explicit path injection follows the same validated write as a selected path.
    pub fn begin_project_save_to(&mut self, path: PathBuf) -> Result<(), String> {
        let origin = self.save_origin()?;
        self.start_project_write(path, origin, None, write_project)
    }

    fn start_project_write(
        &mut self,
        path: PathBuf,
        origin: SaveOrigin,
        after: Option<Replacement>,
        write: impl FnOnce(&std::path::Path, &Project) -> Result<(), String> + Send + 'static,
    ) -> Result<(), String> {
        self.document_output_allowed(&path)?;
        let project = self.project().clone();
        self.project_save = Some(ProjectSave::start(
            origin,
            after,
            Some(path.clone()),
            move || {
                write(&path, &project)?;
                Ok(Outcome::Written(path))
            },
        )?);
        Ok(())
    }

    /// Synchronous API for tools and existing callers, outside the render loop.
    pub fn save_project_to(&mut self, path: PathBuf) -> Result<(), String> {
        self.begin_project_save_to(path)?;
        self.wait_for_project_save()
    }

    pub fn wait_for_project_save(&mut self) -> Result<(), String> {
        let context = egui::Context::default();
        while self.project_save_busy() {
            if let Some(result) = self.poll_project_save(&context) {
                return result.map(|_| ());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    }

    pub(super) fn poll_project_save(
        &mut self,
        context: &egui::Context,
    ) -> Option<Result<bool, String>> {
        let save = self.project_save.as_ref()?;
        let outcome = match save.receiver.try_recv() {
            Ok(outcome) => outcome,
            Err(mpsc::TryRecvError::Empty) => {
                context.request_repaint_after(Duration::from_millis(20));
                return None;
            }
            Err(mpsc::TryRecvError::Disconnected) => Err("project.io".into()),
        };
        let save = self.project_save.take().unwrap();
        self.worker.poll();
        self.sync_applications();
        let result = if !self.save_origin_current(save.origin) {
            Err("state.revision_conflict".into())
        } else {
            match outcome {
                #[cfg(not(target_arch = "wasm32"))]
                Ok(Outcome::Chosen(Some(path))) => {
                    match self.start_project_write(path, save.origin, save.after, write_project) {
                        Ok(()) => {
                            context.request_repaint();
                            return None;
                        }
                        Err(error) => Err(error),
                    }
                }
                #[cfg(not(target_arch = "wasm32"))]
                Ok(Outcome::Chosen(None)) => Ok(false),
                Ok(Outcome::Written(path)) => {
                    self.path = Some(path);
                    self.editor.mark_saved();
                    #[cfg(not(target_arch = "wasm32"))]
                    self.collaboration.finish_copy();
                    self.error = None;
                    if let Some(action) = save.after {
                        self.pending = None;
                        self.replace_now(action);
                    }
                    Ok(true)
                }
                #[cfg(target_arch = "wasm32")]
                Ok(Outcome::BrowserWritten) => {
                    self.editor.mark_saved();
                    self.browser_recovery.recovered = false;
                    self.error = None;
                    if let Some(action) = save.after {
                        self.pending = None;
                        self.replace_now(action);
                    }
                    Ok(true)
                }
                Err(error) => {
                    self.journal.record(TechnicalEvent::ProjectSaveFailed);
                    Err(error)
                }
            }
        };
        if let Err(error) = &result {
            self.error = Some(error.clone());
        }
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable as _};

    fn edit(workbench: &mut Workbench) {
        workbench
            .editor
            .apply(
                workbench.editor.revision(),
                Edit::Add {
                    kind: DeviceKind::Notebook,
                    x: 50.,
                    y: 50.,
                },
            )
            .unwrap();
    }

    #[test]
    fn picker_wait_keeps_the_frame_live_and_cancellation_preserves_the_confirmation() {
        let mut app = Workbench::new().unwrap();
        edit(&mut app);
        let expected = app.project().clone();
        app.pending = Some(Replacement::New);
        let (release, wait) = mpsc::channel();
        app.begin_project_save_with_picker(Some(Replacement::New), move || {
            wait.recv().unwrap();
            None
        })
        .unwrap();
        let mut harness = Harness::builder()
            .with_size((1320., 880.))
            .build_ui_state(|ui, app| app.show(ui), app);
        harness.step();
        harness.get_by_label("Enregistrement du projet…");
        #[cfg(feature = "ui-snapshots")]
        harness.snapshot("j7-project-save-pending");
        assert!(harness.state().project_save_busy());
        assert!(harness.state().editor.dirty());
        assert_eq!(harness.state().project(), &expected);
        release.send(()).unwrap();
        harness.state_mut().wait_for_project_save().unwrap();
        assert!(!harness.state().project_save_busy());
        assert!(matches!(harness.state().pending, Some(Replacement::New)));
        assert_eq!(harness.state().project(), &expected);
        assert!(harness.state().path.is_none());
        assert!(harness.state().editor.dirty());
    }

    #[test]
    fn selected_and_explicit_paths_share_atomic_write_and_preserve_data_on_error() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("Réseau.sinesi");
        let mut app = Workbench::new().unwrap();
        edit(&mut app);
        let expected = app.project().clone();
        let chosen = path.clone();
        app.begin_project_save_with_picker(None, move || Some(chosen))
            .unwrap();
        app.wait_for_project_save().unwrap();
        assert_eq!(sns_project::load_project(&path).unwrap(), expected);
        assert_eq!(app.path.as_ref(), Some(&path));
        assert!(!app.editor.dirty());

        edit(&mut app);
        let saved = std::fs::read(&path).unwrap();
        let failure = directory.path().join("missing").join("new.sinesi");
        app.begin_project_save_to(failure).unwrap();
        assert!(
            app.wait_for_project_save()
                .unwrap_err()
                .starts_with("project.io")
        );
        assert_eq!(std::fs::read(&path).unwrap(), saved);
        assert_eq!(app.path.as_ref(), Some(&path));
        assert!(app.editor.dirty());

        app.save_project_to(path.clone()).unwrap();
        assert_eq!(sns_project::load_project(&path).unwrap(), *app.project());
        assert!(!app.editor.dirty());
    }

    #[test]
    fn stale_selection_never_writes_or_replaces_a_newer_document() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("keep.sinesi");
        let original = b"existing destination";
        std::fs::write(&path, original).unwrap();
        for change_generation in [false, true] {
            let mut app = Workbench::new().unwrap();
            let chosen = path.clone();
            let (release, wait) = mpsc::channel();
            app.begin_project_save_with_picker(Some(Replacement::New), move || {
                wait.recv().unwrap();
                Some(chosen)
            })
            .unwrap();
            if change_generation {
                app.worker
                    .restart(app.project().clone(), app.launch_wait_factor);
                app.wait_for_worker().unwrap();
            } else {
                edit(&mut app);
            }
            let current = app.project().clone();
            release.send(()).unwrap();
            assert_eq!(
                app.wait_for_project_save().unwrap_err(),
                "state.revision_conflict"
            );
            assert_eq!(std::fs::read(&path).unwrap(), original);
            assert_eq!(app.project(), &current);
            assert!(app.path.is_none());
        }
    }

    #[test]
    fn a_slow_writer_reserves_its_destination_and_only_acknowledges_its_revision() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("frozen.sinesi");
        let mut app = Workbench::new().unwrap();
        edit(&mut app);
        let expected = app.project().clone();
        let origin = app.save_origin().unwrap();
        let (release, wait) = mpsc::channel();
        app.start_project_write(path.clone(), origin, None, move |path, project| {
            wait.recv().unwrap();
            write_project(path, project)
        })
        .unwrap();
        assert!(app.poll_project_save(&egui::Context::default()).is_none());
        assert!(app.document_output_allowed(&path).is_err());
        assert!(app.preferences_output_allowed(&path).is_err());
        assert!(app.begin_png_export(path.clone()).is_err());
        assert!(app.begin_project_save_to(path.clone()).is_err());
        assert!(app.begin_checkpoint_restore(vec![]).is_err());
        app.request_close();
        assert!(!app.close_confirmed);
        assert!(!app.session_close_ready(&egui::Context::default()));

        // An injected revision change must never be marked saved by an older receipt.
        edit(&mut app);
        let current = app.project().clone();
        release.send(()).unwrap();
        assert_eq!(
            app.wait_for_project_save().unwrap_err(),
            "state.revision_conflict"
        );
        assert_eq!(sns_project::load_project(&path).unwrap(), expected);
        assert_eq!(app.project(), &current);
        assert!(app.path.is_none());
        assert!(app.editor.dirty());
        assert!(!app.close_confirmed);
    }

    #[test]
    fn replacement_and_quit_happen_after_a_successful_save_and_preserve_the_saved_project() {
        let directory = tempfile::tempdir().unwrap();
        for close in [false, true] {
            let mut app = Workbench::new().unwrap();
            edit(&mut app);
            let project = app.project().clone();
            let action = if close {
                Replacement::Close
            } else {
                Replacement::New
            };
            app.pending = Some(action);
            let path = directory.path().join(format!("before-{close}.sinesi"));
            let selected = path.clone();
            app.begin_project_save_with_picker(Some(action), move || Some(selected))
                .unwrap();
            assert!(app.pending.is_some());
            assert!(!app.close_confirmed);
            app.wait_for_project_save().unwrap();
            assert_eq!(sns_project::load_project(&path).unwrap(), project);
            assert!(app.pending.is_none());
            assert_eq!(app.close_confirmed, close);
            if close {
                assert!(!app.editor.dirty());
            } else {
                assert!(app.project().devices.is_empty());
            }
        }
    }

    #[test]
    fn saving_to_preferences_is_refused_after_selection_and_preserves_pending_replacement() {
        let directory = tempfile::tempdir().unwrap();
        let settings = directory.path().join("profile.json");
        std::fs::write(&settings, b"preferences").unwrap();
        let mut app = Workbench::new().unwrap();
        app.settings_path = Some(settings.clone());
        edit(&mut app);
        app.pending = Some(Replacement::Close);
        app.begin_project_save_with_picker(Some(Replacement::Close), move || Some(settings))
            .unwrap();
        assert_eq!(
            app.wait_for_project_save().unwrap_err(),
            "settings.project_path_conflict"
        );
        assert_eq!(
            std::fs::read(directory.path().join("profile.json")).unwrap(),
            b"preferences"
        );
        assert!(matches!(app.pending, Some(Replacement::Close)));
        assert!(app.editor.dirty());
        assert!(!app.close_confirmed);
    }
}

#[cfg(test)]
mod confirmation_tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable as _};

    #[test]
    fn save_and_continue_button_waits_for_the_project_write_before_quitting() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("project.sinesi");
        let mut app = Workbench::new().unwrap();
        app.save_project_to(path.clone()).unwrap();
        app.apply(Edit::Add {
            kind: DeviceKind::Notebook,
            x: 50.,
            y: 50.,
        });
        let expected = app.project().clone();
        app.request_close();
        let mut harness = Harness::builder()
            .with_size((1320., 880.))
            .with_max_steps(60)
            .build_ui_state(|ui, app| app.show(ui), app);
        harness.run();
        harness.get_by_label("Enregistrer et continuer").click();
        harness.step();
        harness.state_mut().wait_for_project_save().unwrap();
        assert_eq!(sns_project::load_project(&path).unwrap(), expected);
        assert!(harness.state().close_confirmed);
        assert!(!harness.state().editor.dirty());
    }
}
