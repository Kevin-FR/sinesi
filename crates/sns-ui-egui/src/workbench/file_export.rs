//! File exports use the document export task and existing domain serializers.
use super::*;
use sns_trace::ExportFormat;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FileExport {
    TrafficText,
    Trace(ExportFormat),
    ImportReport,
    Runtime(bool),
    Svg,
}

impl FileExport {
    pub(super) fn dialog(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Self::TrafficText => ("export_text", "TXT", "txt", "traffic.txt"),
            Self::Trace(ExportFormat::Jsonl) => {
                ("export_jsonl", "JSONL", "jsonl", "trace-lan.jsonl")
            }
            Self::Trace(ExportFormat::Csv) => ("export_csv", "CSV", "csv", "trace-lan.csv"),
            Self::ImportReport => ("import_export_report", "JSON", "json", "import-report.json"),
            Self::Runtime(true) => ("runtime_save_checkpoint", "JSON", "json", "checkpoint.json"),
            Self::Runtime(false) => ("runtime_save_recording", "JSON", "json", "recording.json"),
            Self::Svg => ("export_svg", "SVG", "svg", "network.svg"),
        }
    }
}

#[derive(Clone)]
pub(super) struct ExportOrigin {
    epoch: u64,
    revision: u64,
    mode: Mode,
    run: Id,
}

impl ExportOrigin {
    pub(super) fn capture(app: &Workbench) -> Self {
        Self {
            epoch: app.worker.epoch,
            revision: app.editor.revision(),
            mode: app.mode,
            run: app.run_id().clone(),
        }
    }
    pub(super) fn current(&self, app: &Workbench) -> bool {
        self.epoch == app.worker.epoch
            && self.revision == app.editor.revision()
            && self.mode == app.mode
            && &self.run == app.run_id()
            && !app.worker.pending_commands()
    }
}

impl Workbench {
    pub(super) fn file_export_ready(&self) -> Result<(), String> {
        if self.document_export_busy()
            || self.runtime_busy()
            || self.project_save_busy()
            || self.document_load.is_some()
            || self.import_ui.receiver.is_some()
            || self.session_ui.loading
            || self.worker.pending_commands()
        {
            return Err("state.pending_commands".into());
        }
        Ok(())
    }

    pub(super) fn file_export_busy(&self, kind: FileExport) -> bool {
        self.document_export_busy() && self.export_ui.file_kind == Some(kind)
    }
    pub(super) fn runtime_export_busy(&self) -> bool {
        self.document_export_busy()
            && matches!(self.export_ui.file_kind, Some(FileExport::Runtime(_)))
    }
    pub fn trace_export_busy(&self) -> bool {
        self.document_export_busy()
            && matches!(
                self.export_ui.file_kind,
                Some(FileExport::Trace(_) | FileExport::TrafficText)
            )
    }
    pub(super) fn file_export_failed(&mut self, error: String) {
        self.journal.record(TechnicalEvent::ExportFailed);
        self.set_file_export_error(error);
    }
    pub(super) fn set_file_export_error(&mut self, error: String) {
        self.export_ui.set_error(error.clone());
        self.error = Some(error);
    }
    pub(super) fn choose_file_export(&mut self, kind: FileExport) {
        self.choose_document_export(export_ui::Format::File(kind));
    }

    pub fn begin_trace_export(
        &mut self,
        path: PathBuf,
        format: ExportFormat,
    ) -> Result<(), String> {
        self.begin_file_export(path, FileExport::Trace(format))
    }
    pub fn begin_traffic_text_export(&mut self, path: PathBuf) -> Result<(), String> {
        self.begin_file_export(path, FileExport::TrafficText)
    }
    pub fn begin_import_report_export(&mut self, path: PathBuf) -> Result<(), String> {
        self.begin_file_export(path, FileExport::ImportReport)
    }
    pub fn begin_svg_export(&mut self, path: PathBuf) -> Result<(), String> {
        self.begin_file_export(path, FileExport::Svg)
    }
    /// The engine owner captures runtime files; selection and tools share this operation.
    pub fn export_runtime_to(&mut self, path: PathBuf, checkpoint: bool) -> Result<(), String> {
        self.begin_file_export(path, FileExport::Runtime(checkpoint))
    }

    pub(super) fn begin_file_export(
        &mut self,
        path: PathBuf,
        kind: FileExport,
    ) -> Result<(), String> {
        if kind == FileExport::Svg {
            self.worker.poll();
            self.sync_applications();
            if self.mode == Mode::Simulation && !self.worker.current() {
                return Err("state.pending_commands".into());
            }
        }
        self.file_export_ready()?;
        self.export_output_allowed(&path)?;
        match kind {
            FileExport::Svg => {
                let (project, labels, diagram) = self.export_scene_source();
                let transparent = self.export_background_is_transparent();
                self.start_file_export(path, kind, move |path| {
                    let scene = sns_render::Scene::build_with_labels(&project, diagram, &labels)
                        .map_err(|error| error.to_string())?;
                    let bytes = sns_render::render_svg(&scene, transparent)
                        .map_err(|error| error.to_string())?;
                    export_ui::write_export(path, "image/svg+xml", &bytes, true)
                })
            }
            FileExport::Trace(_) | FileExport::TrafficText => {
                self.traffic.query.validate().map_err(|e| e.to_string())?;
                let events = self.worker.view.trace.clone();
                let filter = self.traffic.clone();
                let text = self.filter.clone();
                let language = self.language;
                self.start_file_export(path, kind, move |path| {
                    let bytes = match kind {
                        FileExport::Trace(format) => sns_trace::export(
                            events.iter().filter(|e| filter.matches(e, &text)),
                            format,
                        )
                        .map_err(|e| e.to_string())?,
                        _ => filter.export_text(&events, &text, language).into_bytes(),
                    };
                    // Keep the established 8 MiB text / 64 MiB structured limits.
                    let mime = match kind {
                        FileExport::Trace(ExportFormat::Jsonl) => "application/x-ndjson",
                        FileExport::Trace(ExportFormat::Csv) => "text/csv",
                        _ => "text/plain",
                    };
                    export_ui::write_export(path, mime, &bytes, kind != FileExport::TrafficText)
                })
            }
            FileExport::ImportReport => {
                let report = self
                    .import_report()
                    .cloned()
                    .ok_or("import.worker_failed")?;
                self.start_file_export(path, kind, move |path| {
                    let bytes = serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?;
                    export_ui::write_export(path, "application/json", &bytes, false)
                })
            }
            FileExport::Runtime(checkpoint) => {
                if self.mode != Mode::Simulation {
                    return Err("state.not_paused".into());
                }
                let (tx, rx) = std::sync::mpsc::sync_channel(1);
                self.worker.capture(checkpoint, tx)?;
                #[cfg(target_arch = "wasm32")]
                self.worker.poll();
                self.runtime_ui.saved = false;
                self.start_file_export(path, kind, move |path| {
                    #[cfg(not(target_arch = "wasm32"))]
                    let result = rx.recv();
                    #[cfg(target_arch = "wasm32")]
                    let result = rx.try_recv();
                    let bytes = result.map_err(|_| "runtime.worker_failed".to_owned())??;
                    export_ui::write_export(path, "application/json", &bytes, true)
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable as _};
    use std::{
        sync::mpsc,
        time::{Duration, Instant},
    };

    const KINDS: [FileExport; 7] = [
        FileExport::TrafficText,
        FileExport::Trace(ExportFormat::Jsonl),
        FileExport::Trace(ExportFormat::Csv),
        FileExport::ImportReport,
        FileExport::Runtime(true),
        FileExport::Runtime(false),
        FileExport::Svg,
    ];

    /// F-DOC-006 : les sélecteurs bureau et web proposent les mêmes formats.
    #[test]
    fn document_exports_offer_png_pdf_and_svg() {
        use super::super::export_ui::Format;
        let formats = [Format::Png, Format::Pdf, Format::Diagnostic]
            .into_iter()
            .chain(KINDS.into_iter().map(Format::File));
        let mut extensions = Vec::new();
        for format in formats {
            let (_, _, extension, filename) = format.dialog();
            assert!(filename.ends_with(&format!(".{extension}")), "{filename}");
            extensions.push(extension);
        }
        assert_eq!(Format::Png.dialog().2, "png");
        assert_eq!(Format::Pdf.dialog().2, "pdf");
        assert_eq!(
            FileExport::Svg.dialog(),
            ("export_svg", "SVG", "svg", "network.svg")
        );
        assert!(
            extensions
                .iter()
                .all(|e| ["png", "pdf", "json", "jsonl", "csv", "txt", "svg"].contains(e))
        );
    }

    fn app() -> Workbench {
        let scenario = sns_project::parse_scenario(include_bytes!(
            "../../../../fixtures/valid/network-scenario.json"
        ))
        .unwrap();
        let mut engine =
            sns_engine::Engine::new(scenario, None, sns_engine::Limits::default()).unwrap();
        for _ in 0..24 {
            engine.step().unwrap();
        }
        let mut app = Workbench::from_project(engine.project().clone()).unwrap();
        app.worker = Worker::from_engine(engine).unwrap();
        app.mode = Mode::Simulation;
        app.wait_for_worker().unwrap();
        app.filter = "icmp".into();
        assert!(!app.filtered_event_ids().is_empty());
        app.import_ui.report = Some(
            sns_filius_import::import(
                include_bytes!("../../../../fixtures/legacy/lan.fls"),
                "lan.fls",
            )
            .unwrap()
            .report,
        );
        app
    }
    fn finish(app: &mut Workbench) {
        let until = Instant::now() + Duration::from_secs(5);
        while app.document_export_busy() {
            app.poll_document_export(&egui::Context::default());
            assert!(Instant::now() < until, "export timeout");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fn selected(app: &mut Workbench, kind: FileExport, path: PathBuf) {
        app.begin_export_selection(export_ui::Format::File(kind), move || Some(path))
            .unwrap();
        finish(app);
    }
    fn edit(app: &mut Workbench) {
        app.editor
            .apply(
                app.editor.revision(),
                Edit::Add {
                    kind: DeviceKind::Notebook,
                    x: 0.,
                    y: 0.,
                },
            )
            .unwrap();
    }

    #[test]
    fn selected_and_explicit_file_exports_match_in_six_languages_and_both_views() {
        let dir = tempfile::tempdir().unwrap();
        for language in Language::ALL {
            for diagram in [false, true] {
                let mut app = app();
                app.choose_language(language);
                app.art.diagram = diagram;
                let project = app.project().clone();
                let trace = app.trace().to_vec();
                for (n, kind) in KINDS.into_iter().enumerate() {
                    let direct = dir.path().join(format!("direct-{n}"));
                    let chosen = dir.path().join(format!("choisi Réseau-{n}"));
                    match kind {
                        FileExport::TrafficText => app.begin_traffic_text_export(direct.clone()),
                        FileExport::Trace(format) => app.begin_trace_export(direct.clone(), format),
                        FileExport::ImportReport => app.begin_import_report_export(direct.clone()),
                        FileExport::Svg => app.begin_svg_export(direct.clone()),
                        FileExport::Runtime(checkpoint) => {
                            app.export_runtime_to(direct.clone(), checkpoint)
                        }
                    }
                    .unwrap();
                    finish(&mut app);
                    assert!(app.document_export_error().is_none(), "{:?}", app.error);
                    selected(&mut app, kind, chosen.clone());
                    assert!(app.document_export_error().is_none(), "{:?}", app.error);
                    let bytes = std::fs::read(chosen).unwrap();
                    assert_eq!(bytes, std::fs::read(direct).unwrap());
                    match kind {
                        FileExport::Svg => {
                            let svg = std::str::from_utf8(&bytes).unwrap();
                            assert!(svg.starts_with("<svg") && svg.contains("<path"));
                            assert!(svg.ends_with("</svg>"));
                        }
                        FileExport::Runtime(true) => {
                            let restored = sns_engine::Checkpoint::from_bytes(&bytes)
                                .unwrap()
                                .restore()
                                .unwrap();
                            assert_eq!(restored.trace(), trace);
                            assert!(app.runtime_ui.saved);
                        }
                        FileExport::Runtime(false) => {
                            let replayed = sns_engine::Recording::from_bytes(&bytes)
                                .unwrap()
                                .replay()
                                .unwrap();
                            assert_eq!(replayed.trace(), trace);
                        }
                        FileExport::ImportReport => {
                            let report: sns_filius_import::ImportReport =
                                serde_json::from_slice(&bytes).unwrap();
                            assert_eq!(
                                report.source_sha256,
                                app.import_report().unwrap().source_sha256
                            );
                            assert!(!report.execution_performed);
                        }
                        FileExport::Trace(ExportFormat::Jsonl) => {
                            let ids: Vec<_> = String::from_utf8(bytes)
                                .unwrap()
                                .lines()
                                .map(|line| {
                                    serde_json::from_str::<sns_engine::TraceEvent>(line)
                                        .unwrap()
                                        .event_id
                                })
                                .collect();
                            assert_eq!(ids, app.filtered_event_ids());
                        }
                        FileExport::Trace(ExportFormat::Csv) => assert_eq!(
                            String::from_utf8(bytes).unwrap().lines().count(),
                            app.filtered_event_ids().len() + 1
                        ),
                        FileExport::TrafficText => {
                            let text = String::from_utf8(bytes).unwrap();
                            assert!(text.starts_with(language.text("number")));
                            assert_eq!(text.lines().count(), app.filtered_event_ids().len() + 1);
                        }
                    }
                    assert_eq!(app.project(), &project);
                    assert_eq!(app.trace(), trace);
                }
            }
        }
    }

    #[test]
    fn selection_renders_waiting_frame_and_cancellation_keeps_document_and_confirmation() {
        let mut app = app();
        let project = app.project().clone();
        app.pending = Some(Replacement::Close);
        let (release, wait) = mpsc::channel();
        app.begin_export_selection(
            export_ui::Format::File(FileExport::TrafficText),
            move || {
                wait.recv().unwrap();
                None
            },
        )
        .unwrap();
        let mut h = Harness::builder()
            .with_size((1320., 880.))
            .build_ui_state(|ui, app| app.show(ui), app);
        h.step();
        h.get_by_label(Language::Fr.text("document_export_working"));
        #[cfg(feature = "ui-snapshots")]
        h.snapshot("j7-export-destination-pending");
        assert!(h.state().document_export_busy());
        release.send(()).unwrap();
        finish(h.state_mut());
        assert_eq!(h.state().project(), &project);
        assert!(matches!(h.state().pending, Some(Replacement::Close)));
        assert!(!h.state().close_confirmed);
        assert!(h.state().document_export_error().is_none());
    }

    #[test]
    fn cancelling_runtime_destination_leaves_the_simulation_running() {
        let mut app = app();
        app.worker.submit(Job::Running(true));
        app.wait_for_worker().unwrap();
        assert!(app.worker.view.running);
        app.begin_export_selection(export_ui::Format::File(FileExport::Runtime(true)), || None)
            .unwrap();
        finish(&mut app);
        app.wait_for_worker().unwrap();
        assert!(app.worker.view.running);
        assert!(!app.runtime_ui.saved);
        app.worker.submit(Job::Running(false));
        app.wait_for_worker().unwrap();
    }

    #[test]
    fn obsolete_selections_never_write_after_revision_epoch_or_mode_changes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("keep.json");
        for kind in KINDS {
            for change in 0..3 {
                std::fs::write(&path, b"keep original").unwrap();
                let mut app = app();
                let chosen = path.clone();
                let (release, wait) = mpsc::channel();
                app.begin_export_selection(export_ui::Format::File(kind), move || {
                    wait.recv().unwrap();
                    Some(chosen)
                })
                .unwrap();
                match change {
                    0 => edit(&mut app),
                    1 => {
                        app.worker
                            .restart(app.project().clone(), app.launch_wait_factor);
                        app.wait_for_worker().unwrap();
                    }
                    _ => app.mode = Mode::Documentation,
                }
                release.send(()).unwrap();
                finish(&mut app);
                assert_eq!(std::fs::read(&path).unwrap(), b"keep original");
                assert_eq!(app.document_export_error(), Some("state.revision_conflict"));
                assert!(!app.runtime_ui.saved);
            }
        }
    }

    #[test]
    fn selected_destinations_and_explicit_paths_protect_project_preferences_and_report_io_errors() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("project.sinesi");
        let prefs = dir.path().join("prefs.json");
        for kind in KINDS {
            let mut app = app();
            std::fs::write(&source, b"project").unwrap();
            std::fs::write(&prefs, b"preferences").unwrap();
            app.path = Some(source.clone());
            app.settings_path = Some(prefs.clone());
            for path in [&source, &prefs] {
                assert!(app.begin_file_export(path.clone(), kind).is_err());
                selected(&mut app, kind, path.clone());
                assert!(app.document_export_error().is_some());
            }
            selected(&mut app, kind, dir.path().join("missing").join("out.json"));
            assert!(
                app.document_export_error()
                    .unwrap()
                    .starts_with("project.io")
            );
            assert_eq!(std::fs::read(&source).unwrap(), b"project");
            assert_eq!(std::fs::read(&prefs).unwrap(), b"preferences");
            assert_eq!(app.project_path(), Some(source.as_path()));
        }
    }

    #[test]
    fn slow_write_reserves_destination_defers_close_and_rejects_a_stale_receipt() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("record.json");
        let mut app = app();
        let (release, wait) = mpsc::channel();
        app.start_file_export(path.clone(), FileExport::Runtime(true), move |path| {
            wait.recv().unwrap();
            sns_project::atomic_write_runtime(path, b"captured snapshot").map_err(|e| e.to_string())
        })
        .unwrap();
        assert!(app.runtime_busy());
        assert!(app.preferences_output_allowed(&path).is_err());
        assert!(app.save_project_to(path.clone()).is_err());
        assert!(app.begin_png_export(path.clone()).is_err());
        assert!(app.begin_checkpoint_restore(vec![]).is_err());
        assert!(app.begin_recording_replay(vec![]).is_err());
        assert!(
            app.begin_trace_export(path.clone(), ExportFormat::Jsonl)
                .is_err()
        );
        assert!(!app.session_close_ready(&egui::Context::default()));
        edit(&mut app);
        release.send(()).unwrap();
        finish(&mut app);
        assert_eq!(std::fs::read(path).unwrap(), b"captured snapshot");
        assert_eq!(app.document_export_error(), Some("state.revision_conflict"));
        assert!(!app.runtime_ui.saved);
    }
}
