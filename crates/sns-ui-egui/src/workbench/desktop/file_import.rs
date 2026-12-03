//! Select and read a host file before submitting the ordinary virtual file command.
use super::*;
#[cfg(not(target_arch = "wasm32"))]
use std::{fs::File, io::Read, path::Path};
use std::{sync::mpsc, time::Duration};

pub(super) struct FileImport {
    host: Id,
    application: Id,
    folder: String,
    epoch: u64,
    generation: u64,
    revision: u64,
    cancelled: bool,
    result: mpsc::Receiver<Result<Option<FileCommand>, String>>,
}

impl FileImport {
    pub(super) fn folder_for(&self, host: &Id, application: &Id) -> Option<&str> {
        (&self.host == host && &self.application == application).then_some(self.folder.as_str())
    }

    pub(super) fn cancel_for(&mut self, host: &Id, application: &Id) {
        if self.folder_for(host, application).is_some() {
            self.cancelled = true;
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn prepare_write(path: &Path, folder: &str) -> Result<FileCommand, String> {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("fs.invalid_path")?;
    let metadata = std::fs::metadata(path).map_err(|_| "project.io")?;
    if !metadata.is_file() {
        return Err("fs.invalid_path".into());
    }
    let file = File::open(path).map_err(|_| "project.io")?;
    let mut bytes = Vec::new();
    file.take((sns_vfs::MAX_HOST_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "project.io")?;
    prepare_bytes(name, folder, &bytes)
}

fn prepare_bytes(name: &str, folder: &str, bytes: &[u8]) -> Result<FileCommand, String> {
    if bytes.len() > sns_vfs::MAX_HOST_BYTES {
        return Err("resource.limit_exceeded".into());
    }
    let destination = sns_vfs::resolve(folder, name).map_err(|error| error.to_string())?;
    let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        "image/gif"
    } else if bytes.starts_with(b"BM") {
        "image/bmp"
    } else if std::str::from_utf8(bytes).is_ok() {
        "text/plain"
    } else {
        "application/octet-stream"
    };
    Ok(FileCommand::Write {
        path: destination,
        media_type: mime.into(),
        data_base64: STANDARD.encode(bytes),
        overwrite: false,
    })
}

impl Workbench {
    #[cfg(target_arch = "wasm32")]
    pub(super) fn choose_host_file(&mut self, host: &Id, application: &Id, folder: &str) {
        if self.desktop.file_import.is_some()
            || self.mode != Mode::Simulation
            || self.worker.pending_commands()
        {
            self.error = Some("state.pending_commands".into());
            return;
        }
        let title = self.language.text("import_file");
        let folder_owned = folder.to_owned();
        let (sender, result) = mpsc::sync_channel(1);
        wasm_bindgen_futures::spawn_local(async move {
            let outcome = host_browser::select(title, &[], sns_vfs::MAX_HOST_BYTES)
                .await
                .and_then(|selection| {
                    selection
                        .map(|(name, bytes)| prepare_bytes(&name, &folder_owned, &bytes))
                        .transpose()
                });
            let _ = sender.send(outcome);
        });
        self.desktop.file_import = Some(FileImport {
            host: host.clone(),
            application: application.clone(),
            folder: folder.into(),
            epoch: self.worker.epoch,
            generation: self.worker.view.generation,
            revision: self.worker.view.revision,
            cancelled: false,
            result,
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn choose_host_file(&mut self, host: &Id, application: &Id, folder: &str) {
        let title = self.language.text("import_file");
        if let Err(error) = self.begin_host_file_import(host, application, folder, move || {
            pollster::block_on(rfd::AsyncFileDialog::new().set_title(title).pick_file())
                .map(|file| file.path().to_path_buf())
        }) {
            self.error = Some(error);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn begin_host_file_import(
        &mut self,
        host: &Id,
        application: &Id,
        folder: &str,
        select: impl FnOnce() -> Option<PathBuf> + Send + 'static,
    ) -> Result<(), String> {
        if self.desktop.file_import.is_some()
            || self.mode != Mode::Simulation
            || self.worker.pending_commands()
        {
            return Err("state.pending_commands".into());
        }
        let (sender, result) = mpsc::sync_channel(1);
        let destination = folder.to_owned();
        std::thread::Builder::new()
            .name("sinesi-host-file-import".into())
            .spawn(move || {
                let outcome = select()
                    .map(|path| prepare_write(&path, &destination))
                    .transpose();
                let _ = sender.send(outcome);
            })
            .map_err(|_| "project.io".to_owned())?;
        self.desktop.file_import = Some(FileImport {
            host: host.clone(),
            application: application.clone(),
            folder: folder.into(),
            epoch: self.worker.epoch,
            generation: self.worker.view.generation,
            revision: self.worker.view.revision,
            cancelled: false,
            result,
        });
        Ok(())
    }

    pub(in crate::workbench) fn poll_host_file_import(&mut self, context: &egui::Context) {
        let Some(import) = &self.desktop.file_import else {
            return;
        };
        if self.mode != Mode::Simulation || import.epoch != self.worker.epoch {
            self.desktop.file_import = None;
            context.request_repaint();
            return;
        }
        if self.worker.pending_commands() {
            context.request_repaint_after(Duration::from_millis(20));
            return;
        }
        if !import.cancelled
            && (import.generation != self.worker.view.generation
                || import.revision != self.worker.view.revision
                || !self.worker.view.hosts.iter().any(|host| {
                    host.device == import.host
                        && host.applications.iter().any(|app| {
                            app.id == import.application
                                && app.visible
                                && Software::parse(&app.software) == Some(Software::FileExplorer)
                        })
                }))
        {
            self.desktop.file_import = None;
            context.request_repaint();
            return;
        }
        let outcome = match import.result.try_recv() {
            Ok(outcome) => outcome,
            Err(mpsc::TryRecvError::Disconnected) => Err("project.io".into()),
            Err(mpsc::TryRecvError::Empty) => {
                context.request_repaint_after(Duration::from_millis(20));
                return;
            }
        };
        let import = self.desktop.file_import.take().unwrap();
        context.request_repaint();
        if import.cancelled {
            return;
        }
        match outcome {
            Ok(Some(command)) => self.file_command(&import.host, &import.application, command),
            Ok(None) => {}
            Err(error) => self.error = Some(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    use std::time::Instant;

    fn setup() -> (Workbench, Id, Id, Id) {
        let project =
            sns_project::parse_project(include_bytes!("../../../../../fixtures/valid/lan.json"))
                .unwrap();
        let mut workbench = Workbench::new().unwrap();
        workbench.install_document(Editor::new(project).unwrap(), None);
        workbench.set_mode(Mode::Simulation);
        workbench.wait_for_worker().unwrap();

        let host = Id::new("host-a").unwrap();
        let other_host = Id::new("host-b").unwrap();
        let application = Id::new("explorer-test").unwrap();
        workbench.app_command(
            &host,
            AppCommand::Install {
                application: application.clone(),
                software: Software::FileExplorer,
            },
        );
        workbench.app_command(
            &host,
            AppCommand::OpenView {
                application: application.clone(),
            },
        );
        workbench.file_command(
            &host,
            &application,
            FileCommand::Mkdir {
                path: "/cours".into(),
            },
        );
        workbench.wait_for_worker().unwrap();
        assert!(workbench.worker.view.error.is_none());
        (workbench, host, other_host, application)
    }

    fn finish(workbench: &mut Workbench) {
        let context = egui::Context::default();
        let deadline = Instant::now() + Duration::from_secs(5);
        while workbench.desktop.file_import.is_some() {
            assert!(Instant::now() < deadline, "host file import did not finish");
            workbench.worker.poll();
            workbench.poll_host_file_import(&context);
            std::thread::sleep(Duration::from_millis(1));
        }
        workbench.wait_for_worker().unwrap();
    }

    #[test]
    fn host_file_import_keeps_original_host_and_folder_and_refuses_overwrite() {
        let (mut workbench, host, other_host, application) = setup();
        let folder = tempfile::tempdir().unwrap();
        let image = folder.path().join("Schéma.png");
        let contents = b"\x89PNG\r\n\x1a\nexample";
        std::fs::write(&image, contents).unwrap();
        let (release, selected) = mpsc::channel();
        let picked = image.clone();
        workbench
            .begin_host_file_import(&host, &application, "/cours", move || {
                selected.recv().unwrap();
                Some(picked)
            })
            .unwrap();
        workbench.poll_host_file_import(&egui::Context::default());
        assert!(workbench.desktop.file_import.is_some());
        assert!(
            workbench
                .begin_host_file_import(&host, &application, "/", || None)
                .is_err()
        );
        workbench.desktop.host = Some(other_host.clone());
        release.send(()).unwrap();
        finish(&mut workbench);
        let original = workbench.project().device(&host).unwrap().files.clone();
        let imported = original
            .iter()
            .find(|f| f.path == "/cours/Schéma.png")
            .unwrap();
        assert_eq!(imported.media_type, "image/png");
        assert_eq!(STANDARD.decode(&imported.data_base64).unwrap(), contents);
        assert!(
            workbench
                .project()
                .device(&other_host)
                .unwrap()
                .files
                .is_empty()
        );

        std::fs::write(&image, "replacement").unwrap();
        workbench
            .begin_host_file_import(&host, &application, "/cours", || Some(image))
            .unwrap();
        finish(&mut workbench);
        assert!(
            workbench
                .worker
                .view
                .error
                .as_deref()
                .is_some_and(|error| error.starts_with("fs.already_exists"))
        );
        assert_eq!(workbench.project().device(&host).unwrap().files, original);
    }

    #[test]
    fn host_file_import_cancellation_read_failure_and_size_limit_leave_project_intact() {
        let (mut workbench, host, _, application) = setup();
        let folder = tempfile::tempdir().unwrap();
        let before = workbench.project().clone();
        let oversized = folder.path().join("large");
        File::create(&oversized)
            .unwrap()
            .set_len((sns_vfs::MAX_HOST_BYTES + 1) as u64)
            .unwrap();

        for (path, error) in [
            (None, None),
            (Some(folder.path().join("missing")), Some("project.io")),
            (Some(oversized), Some("resource.limit_exceeded")),
        ] {
            workbench
                .begin_host_file_import(&host, &application, "/cours", move || path)
                .unwrap();
            finish(&mut workbench);
            assert_eq!(workbench.error.as_deref(), error);
            assert_eq!(workbench.project(), &before);
        }
    }

    #[test]
    fn host_file_import_from_an_old_run_cannot_apply_to_a_restarted_workbench() {
        let (mut workbench, host, _, application) = setup();
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("late.txt");
        std::fs::write(&path, "old contents").unwrap();
        workbench
            .begin_host_file_import(&host, &application, "/cours", || Some(path))
            .unwrap();
        workbench.set_mode(Mode::Design);
        workbench.set_mode(Mode::Simulation);
        workbench.wait_for_worker().unwrap();
        let before = workbench.project().clone();
        finish(&mut workbench);
        assert_eq!(workbench.project(), &before);
        assert!(workbench.error.is_none());
    }

    #[test]
    fn host_file_import_cannot_apply_after_leaving_its_desktop_view() {
        for (action, ready_before_click) in
            [("host_desktop.home", true), ("host_desktop.close", false)]
        {
            let (mut workbench, host, _, application) = setup();
            workbench.open_host_desktop(host.clone());
            workbench.open_application(&host, &application, true);
            workbench.wait_for_worker().unwrap();
            let before = workbench.project().clone();
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("late.txt");
            std::fs::write(&path, "late contents").unwrap();
            let (release, selected) = mpsc::channel();
            workbench
                .begin_host_file_import(&host, &application, "/cours", move || {
                    selected.recv().unwrap();
                    Some(path)
                })
                .unwrap();
            let mut harness = egui_kittest::Harness::builder()
                .with_size((1400., 980.))
                .build_ui_state(|ui, state| state.show(ui), workbench);
            for _ in 0..3 {
                harness.step();
            }
            let language = harness.state().language;
            harness.get_by_label(language.text("import_file"));
            let mut release = Some(release);
            if ready_before_click {
                release.take().unwrap().send(()).unwrap();
                let import = harness.state_mut().desktop.file_import.as_mut().unwrap();
                let outcome = import.result.recv_timeout(Duration::from_secs(5)).unwrap();
                let (ready, result) = mpsc::sync_channel(1);
                ready.send(outcome).unwrap();
                import.result = result;
            }
            let position = harness.get_by_label(language.text(action)).rect().center();
            harness.input_mut().events.extend([
                egui::Event::PointerMoved(position),
                egui::Event::PointerButton {
                    pos: position,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: position,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
            harness.step();
            assert!(
                harness
                    .query_by_label(language.text("import_file"))
                    .is_none()
            );
            if let Some(release) = release {
                let workbench = harness.state_mut();
                workbench.open_host_desktop(host.clone());
                workbench.open_application(&host, &application, true);
                workbench.wait_for_worker().unwrap();
                for _ in 0..3 {
                    harness.step();
                }
                harness.get_by_label(language.text("import_file"));
                release.send(()).unwrap();
            }
            finish(harness.state_mut());

            assert_eq!(harness.state().project(), &before, "{action}");
            assert!(harness.state().error.is_none());
        }
    }

    #[test]
    fn replacing_the_document_discards_a_selection_returning_afterwards() {
        let (mut workbench, host, _, application) = setup();
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("ancien.txt");
        std::fs::write(&path, "ancien contenu").unwrap();
        let (release, selected) = mpsc::channel();
        let (notify, returning) = mpsc::channel();
        workbench
            .begin_host_file_import(&host, &application, "/cours", move || {
                selected.recv().unwrap();
                notify.send(()).unwrap();
                Some(path)
            })
            .unwrap();

        let mut new_project = workbench.project().clone();
        new_project.name = "Cours suivant".into();
        let project_path = folder.path().join("Cours suivant.sinesi");
        sns_project::save_project(&project_path, &new_project).unwrap();
        let original_bytes = std::fs::read(&project_path).unwrap();
        workbench.install_document(
            Editor::new(new_project.clone()).unwrap(),
            Some(project_path.clone()),
        );
        workbench.set_mode(Mode::Simulation);
        workbench.wait_for_worker().unwrap();
        release.send(()).unwrap();
        returning.recv_timeout(Duration::from_secs(5)).unwrap();
        finish(&mut workbench);

        assert_eq!(workbench.project(), &new_project);
        assert!(workbench.error.is_none());
        assert_eq!(std::fs::read(project_path).unwrap(), original_bytes);
    }

    #[test]
    fn host_file_import_wait_and_failure_are_accessible_at_150_percent() {
        for language in Language::ALL {
            for diagram in [false, true] {
                let (mut workbench, host, _, application) = setup();
                workbench.choose_language(language);
                workbench.choose_representation(diagram);
                workbench.preferences_ui.display.scale_percent = 150;
                workbench.page = Page::Desktop;
                workbench.desktop.host = Some(host.clone());
                let directory = tempfile::tempdir().unwrap();
                let missing = directory.path().join("missing");
                let (release, selected) = mpsc::channel();
                workbench
                    .begin_host_file_import(&host, &application, "/cours", move || {
                        selected.recv().unwrap();
                        Some(missing)
                    })
                    .unwrap();
                let mut browser = egui_kittest::Harness::builder()
                    .with_size((1400., 980.))
                    .build_ui_state(|ui, state| state.show(ui), workbench);
                browser.step();
                browser.get_by_label(&format!(
                    "{} · /cours",
                    language.text("host_file_import_working")
                ));
                assert!(
                    browser
                        .get_by_label(language.text("import_file"))
                        .accesskit_node()
                        .is_disabled()
                );
                #[cfg(feature = "ui-snapshots")]
                if language == Language::Fr && diagram {
                    browser.snapshot("host-file-import-pending");
                }

                let destination = browser.get_by_label(language.text("path"));
                destination.focus();
                browser.step();
                release.send(()).unwrap();
                finish(browser.state_mut());
                browser.run();

                assert!(
                    !browser
                        .get_by_label(language.text("import_file"))
                        .accesskit_node()
                        .is_disabled()
                );
                assert!(
                    browser
                        .get_by_label(language.text("path"))
                        .accesskit_node()
                        .is_focused()
                );
                browser.get_by_label_contains(language.text("project.io"));
                #[cfg(feature = "ui-snapshots")]
                if language == Language::Fr && diagram {
                    browser.snapshot("host-file-import-failed");
                }
            }
        }
    }

    #[test]
    fn imported_classroom_image_reaches_the_web_client_and_exports_match_the_trace() {
        let directory = tempfile::tempdir().unwrap();
        let root = std::env::var_os("SNS_RECORD_S06")
            .map(PathBuf::from)
            .unwrap_or_else(|| directory.path().to_owned());
        std::fs::create_dir_all(&root).unwrap();
        let mut project = sns_missions::builtin()
            .into_iter()
            .find(|mission| mission.id == "broken-directory")
            .unwrap()
            .project;
        project.name = "Réparer le DNS et ouvrir le schéma du réseau".into();
        project.devices[0].network.dns_server = Some("192.168.1.3".into());
        let mut workbench = Workbench::from_project(project).unwrap();
        workbench.choose_language(Language::Fr);
        workbench.choose_representation(true);
        workbench.set_mode(Mode::Simulation);
        workbench.wait_for_worker().unwrap();

        let host = Id::new("host-b").unwrap();
        let client = Id::new("host-a").unwrap();
        let explorer = Id::new("files-class").unwrap();
        let browser = Id::new("host-a-browser").unwrap();
        workbench.app_command(
            &host,
            AppCommand::Install {
                application: explorer.clone(),
                software: Software::FileExplorer,
            },
        );
        workbench.app_command(
            &host,
            AppCommand::OpenView {
                application: explorer.clone(),
            },
        );
        workbench.wait_for_worker().unwrap();

        let image = include_bytes!("../../../tests/snapshots/j7-project-save-pending.png");
        let html = r#"<h1>Réseau de la classe</h1><img src="/cours.png" alt="Schéma">"#;
        for (name, bytes) in [
            ("cours.png", image.as_slice()),
            ("cours.html", html.as_bytes()),
        ] {
            let path = directory.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            workbench
                .begin_host_file_import(&host, &explorer, "/www", || Some(path))
                .unwrap();
            finish(&mut workbench);
            assert!(workbench.worker.view.error.is_none());
        }

        for (app, port) in [("dns", 53), ("web", 80)] {
            workbench.app_command(
                &host,
                AppCommand::StartServer {
                    application: Id::new(app).unwrap(),
                    port,
                },
            );
        }
        workbench.app_command(
            &client,
            AppCommand::Navigate {
                application: browser.clone(),
                url: "http://www.ecole.test/cours.html".into(),
                fields: None,
            },
        );
        workbench.wait_for_worker().unwrap();
        assert!(workbench.worker.view.error.is_none());
        let url = "http://www.ecole.test:80/cours.png";
        workbench.worker.submit(Job::Speed(10));
        workbench.worker.submit(Job::Running(true));
        let deadline = Instant::now() + Duration::from_secs(12);
        let resource_id =
            loop {
                workbench.worker.poll();
                if let Some(event) = workbench.trace().iter().find(|event| {
                    event.kind == "http.response.received" && event.payload["url"] == url
                }) {
                    assert_eq!(event.payload["status"], 200);
                    break event.event_id.clone();
                }
                assert!(
                    workbench.worker.view.error.is_none(),
                    "{:?}",
                    workbench.worker.view.error
                );
                assert!(
                    Instant::now() < deadline,
                    "the browser did not receive the image: {} facts",
                    workbench.trace().len()
                );
                std::thread::sleep(Duration::from_millis(15));
            };
        workbench.worker.submit(Job::Running(false));
        workbench.wait_for_worker().unwrap();
        let browser_view = &workbench
            .worker
            .view
            .hosts
            .iter()
            .find(|h| h.device == client)
            .unwrap()
            .applications
            .iter()
            .find(|app| app.id == browser)
            .unwrap()
            .browser;
        assert_eq!(browser_view.html, html);
        assert_eq!(browser_view.images[url].media_type, "image/png");
        assert_eq!(
            STANDARD
                .decode(&browser_view.images[url].data_base64)
                .unwrap(),
            image
        );
        assert!(workbench.select_trace_event(&resource_id));
        let observed = workbench
            .trace()
            .iter()
            .find(|event| event.event_id == resource_id)
            .unwrap()
            .clone();
        workbench.traffic.query.correlation = observed.correlation_id.as_str().to_owned();

        let context = egui::Context::default();
        let finish_export = |bench: &mut Workbench| {
            let deadline = Instant::now() + Duration::from_secs(20);
            while bench.document_export_busy() {
                assert!(Instant::now() < deadline, "export did not finish");
                bench.poll_document_export(&context);
                std::thread::sleep(Duration::from_millis(2));
            }
            assert!(bench.document_export_error().is_none());
        };
        workbench
            .begin_trace_export(root.join("echanges.jsonl"), sns_trace::ExportFormat::Jsonl)
            .unwrap();
        finish_export(&mut workbench);
        workbench
            .begin_trace_export(root.join("echanges.csv"), sns_trace::ExportFormat::Csv)
            .unwrap();
        finish_export(&mut workbench);
        workbench.begin_png_export(root.join("schema.png")).unwrap();
        finish_export(&mut workbench);
        let png = image::open(root.join("schema.png")).unwrap();
        assert_eq!(png.width(), workbench.png_export_receipt().unwrap().width);
        workbench
            .begin_pdf_export(root.join("rapport.pdf"))
            .unwrap();
        finish_export(&mut workbench);
        assert!(workbench.pdf_export_receipt().unwrap().packet_rows > 0);
        std::fs::write(
            root.join("reponse-image.json"),
            serde_json::to_vec_pretty(&observed).unwrap(),
        )
        .unwrap();
    }
}
