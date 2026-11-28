//! Native destination selection and CPU export both run outside the UI thread.
use super::*;
use sns_render::{PngOptions, Scene};
use std::{collections::BTreeMap, sync::mpsc};
#[derive(Clone, Debug)]
pub struct PngReceipt {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub revision: u64,
    pub diagram: bool,
    pub clipped_texts: usize,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Format {
    Png,
    Pdf,
    Diagnostic,
    File(file_export::FileExport),
}
impl Format {
    /// Titre, filtre, extension et nom proposés au sélecteur de destination.
    pub(super) fn dialog(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Self::Png => ("export_png", "PNG", "png", "network.png"),
            Self::Pdf => ("export_pdf", "PDF", "pdf", "network-report.pdf"),
            Self::File(kind) => kind.dialog(),
            Self::Diagnostic => (
                "diagnostic_export",
                "JSON",
                "json",
                "sinesi-diagnostic.json",
            ),
        }
    }
}
#[derive(Clone, Debug)]
pub struct PdfReceipt {
    pub path: PathBuf,
    pub pages: usize,
    pub packet_rows: usize,
    pub revision: u64,
    pub diagram: bool,
    pub trace_partial: bool,
    pub clipped_texts: usize,
}
pub(super) enum Outcome {
    #[cfg(not(target_arch = "wasm32"))]
    Chosen(Option<PathBuf>, Format, file_export::ExportOrigin),
    FileWritten(file_export::FileExport, file_export::ExportOrigin),
    PdfWritten(PdfReceipt),
    DiagnosticWritten,
    Written(PngReceipt),
}
#[derive(Default)]
pub(super) struct ExportUi {
    pub open: bool,
    pub(super) return_focus: Option<egui::Id>,
    restore_focus: Option<egui::Id>,
    options: PngOptions,
    task: Option<mpsc::Receiver<Result<Outcome, String>>>,
    destination: Option<PathBuf>,
    saved: Option<PngReceipt>,
    saved_pdf: Option<PdfReceipt>,
    svg_saved: bool,
    error: Option<String>,
    pub(super) diagnostic_saved: bool,
    pub(super) file_kind: Option<file_export::FileExport>,
    selecting: bool,
}
impl ExportUi {
    pub(super) fn set_error(&mut self, error: String) {
        self.error = Some(error);
    }
    pub(super) fn start(
        &mut self,
        name: &str,
        job: impl FnOnce() -> Result<Outcome, String> + Send + 'static,
    ) -> Result<(), String> {
        let (tx, rx) = mpsc::sync_channel(1);
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let _ = tx.send(job());
            })
            .map_err(|e| e.to_string())?;
        #[cfg(target_arch = "wasm32")]
        {
            let _ = name;
            wasm_bindgen_futures::spawn_local(async move {
                let _ = tx.send(job());
            });
        }
        self.task = Some(rx);
        self.file_kind = None;
        self.selecting = false;
        self.destination = None;
        self.error = None;
        self.saved = None;
        self.saved_pdf = None;
        self.svg_saved = false;
        self.diagnostic_saved = false;
        Ok(())
    }
}
impl Workbench {
    pub(super) fn export_selection_busy(&self) -> bool {
        self.export_ui.selecting
    }
    pub fn document_export_busy(&self) -> bool {
        self.export_ui.task.is_some()
    }
    pub fn document_export_error(&self) -> Option<&str> {
        self.export_ui.error.as_deref()
    }
    pub fn png_export_receipt(&self) -> Option<&PngReceipt> {
        self.export_ui.saved.as_ref()
    }
    pub fn png_export_options(&self) -> PngOptions {
        self.export_ui.options
    }
    pub(super) fn export_scene_source(&self) -> (Project, BTreeMap<Id, String>, bool) {
        let project = self.project().clone();
        let labels = project
            .devices
            .iter()
            .map(|d| (d.id.clone(), self.device_label(d)))
            .collect();
        (project, labels, self.art.diagram)
    }

    pub(super) fn export_background_is_transparent(&self) -> bool {
        self.export_ui.options.transparent
    }
    pub(super) fn export_destination_matches(&self, path: &std::path::Path) -> bool {
        self.export_ui
            .destination
            .as_ref()
            .is_some_and(|p| sns_project::destination::same_destination(p, path))
    }
    pub fn pdf_export_receipt(&self) -> Option<&PdfReceipt> {
        self.export_ui.saved_pdf.as_ref()
    }
    pub fn begin_pdf_export(&mut self, path: PathBuf) -> Result<(), String> {
        self.worker.poll();
        self.sync_applications();
        if self.document_export_busy()
            || self.worker.pending_commands()
            || self.runtime_busy()
            || self.import_ui.receiver.is_some()
        {
            return Err("state.pending_commands".into());
        }
        self.export_output_allowed(&path)?;
        let mut snapshot = sns_report::Snapshot::configured(self.project().clone());
        snapshot.revision = self.editor.revision();
        if self.mode == Mode::Simulation && self.worker.current() {
            snapshot.effective = Some(self.worker.view.effective.clone());
            snapshot.events = self.worker.view.trace.clone();
            snapshot.routes = self.worker.view.routes.clone();
            snapshot.time_us = self.worker.view.now;
            snapshot.run_id = Some(self.worker.view.run_id.clone());
        }
        let options = sns_report::ReportOptions {
            language: self.language,
            diagram: self.art.diagram,
        };
        let destination = path.clone();
        self.export_ui.start("network-pdf", move || {
            let report =
                sns_report::Report::build(&snapshot, options).map_err(|e| e.to_string())?;
            let pdf = sns_report::render_pdf(&report).map_err(|e| e.to_string())?;
            write_export(&path, "application/pdf", &pdf.bytes, true)?;
            Ok(Outcome::PdfWritten(PdfReceipt {
                path,
                pages: pdf.pages,
                packet_rows: pdf.packet_rows,
                revision: snapshot.revision,
                diagram: options.diagram,
                trace_partial: pdf.trace_partial,
                clipped_texts: pdf.clipped_scene_texts,
            }))
        })?;
        self.export_ui.destination = Some(destination);
        Ok(())
    }
    pub fn begin_png_export(&mut self, path: PathBuf) -> Result<(), String> {
        self.worker.poll();
        self.sync_applications();
        if self.document_export_busy()
            || self.worker.pending_commands()
            || (self.mode == Mode::Simulation && !self.worker.current())
            || self.runtime_busy()
            || self.import_ui.receiver.is_some()
        {
            return Err("state.pending_commands".into());
        }
        self.export_output_allowed(&path)?;
        let (project, labels, diagram) = self.export_scene_source();
        let revision = self.editor.revision();
        let options = self.export_ui.options;
        let destination = path.clone();
        self.export_ui.start("network-png", move || {
            let scene =
                Scene::build_with_labels(&project, diagram, &labels).map_err(|e| e.to_string())?;
            let image = sns_render::render_png(&scene, options).map_err(|e| e.to_string())?;
            write_export(&path, "image/png", &image.bytes, true)?;
            Ok(Outcome::Written(PngReceipt {
                path,
                width: image.width,
                height: image.height,
                revision,
                diagram,
                clipped_texts: scene.counts().clipped_texts,
            }))
        })?;
        self.export_ui.destination = Some(destination);
        Ok(())
    }
    pub fn begin_diagnostic_export(&mut self, path: PathBuf) -> Result<(), String> {
        if self.document_export_busy() || self.runtime_busy() || self.import_ui.receiver.is_some() {
            return Err("state.pending_commands".into());
        }
        self.export_output_allowed(&path)?;
        let snapshot = self.journal.snapshot();
        let destination = path.clone();
        self.export_ui.start("diagnostic-export", move || {
            snapshot
                .write_to(&path)
                .map_err(|_| "diagnostic.export_failed".to_owned())?;
            Ok(Outcome::DiagnosticWritten)
        })?;
        self.export_ui.destination = Some(destination);
        Ok(())
    }

    pub(super) fn choose_diagnostic_export(&mut self) {
        self.choose_document_export(Format::Diagnostic);
    }

    pub(super) fn poll_document_export(&mut self, ctx: &egui::Context) {
        let outcome = self
            .export_ui
            .task
            .as_ref()
            .and_then(|rx| match rx.try_recv() {
                Ok(o) => Some(o),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(_) => Some(Err("runtime.worker_failed".into())),
            });
        if let Some(outcome) = outcome {
            let file_export = self.export_ui.file_kind.is_some();
            self.export_ui.task = None;
            self.export_ui.destination = None;
            self.export_ui.file_kind = None;
            self.export_ui.selecting = false;
            self.worker.poll();
            self.sync_applications();
            match outcome {
                #[cfg(not(target_arch = "wasm32"))]
                Ok(Outcome::Chosen(Some(path), format, origin)) => {
                    if !origin.current(self) {
                        self.file_export_failed("state.revision_conflict".into());
                    } else if let Err(e) = match format {
                        Format::Png => self.begin_png_export(path),
                        Format::Pdf => self.begin_pdf_export(path),
                        Format::Diagnostic => self.begin_diagnostic_export(path),
                        Format::File(kind) => self.begin_file_export(path, kind),
                    } {
                        self.journal.record(TechnicalEvent::ExportFailed);
                        if matches!(format, Format::File(_)) {
                            self.set_file_export_error(e);
                        } else if format == Format::Diagnostic {
                            self.error = Some(e);
                        } else {
                            self.export_ui.error = Some(e);
                        }
                    }
                }
                #[cfg(not(target_arch = "wasm32"))]
                Ok(Outcome::Chosen(None, _, _)) => {}
                Ok(Outcome::FileWritten(kind, origin)) => {
                    if origin.current(self) {
                        if matches!(kind, file_export::FileExport::Runtime(_)) {
                            self.runtime_ui.saved = true;
                        }
                        if kind == file_export::FileExport::Svg {
                            self.export_ui.svg_saved = true;
                        }
                        self.error = None;
                    } else {
                        self.file_export_failed("state.revision_conflict".into());
                    }
                }
                Ok(Outcome::PdfWritten(receipt)) => self.export_ui.saved_pdf = Some(receipt),
                Ok(Outcome::Written(receipt)) => self.export_ui.saved = Some(receipt),
                Ok(Outcome::DiagnosticWritten) => {
                    self.journal.record(TechnicalEvent::DiagnosticExported);
                    self.export_ui.diagnostic_saved = true;
                }
                Err(e) => {
                    self.journal.record(TechnicalEvent::ExportFailed);
                    if file_export {
                        self.set_file_export_error(e);
                    } else if e == "diagnostic.export_failed" {
                        self.error = Some(e);
                    } else {
                        self.export_ui.error = Some(e);
                    }
                }
            }
            if !self.document_export_busy()
                && let Some(id) = self.export_ui.restore_focus.take()
            {
                ctx.memory_mut(|memory| memory.request_focus(id));
            }
            ctx.request_repaint();
        }
        if self.document_export_busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
    }
    pub(super) fn document_export_window(&mut self, ctx: &egui::Context) {
        if !self.export_ui.open {
            return;
        }
        let l = self.language;
        let mut open =
            !ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let mut choose = None;
        egui::Window::new(l.text("export_network"))
            .id(egui::Id::unique("network-export"))
            .default_pos([430., 210.])
            .default_width(500.)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(l.text("png_content_hint"));
                ui.label(
                    l.format(
                        "png_view",
                        &[(
                            "view",
                            l.text(if self.art.diagram {
                                "view_diagram"
                            } else {
                                "view_icons"
                            }),
                        )],
                    )
                    .unwrap(),
                );
                ui.add_enabled_ui(!self.document_export_busy(), |ui| {
                    let label = ui.label(l.text("png_longest_side"));
                    ui.add(
                        egui::DragValue::new(&mut self.export_ui.options.longest_side)
                            .range(256..=4096)
                            .speed(64.),
                    )
                    .labelled_by(label.id);
                    ui.checkbox(
                        &mut self.export_ui.options.transparent,
                        l.text("png_transparent"),
                    );
                    let png = ui.button(l.text("export_png"));
                    if png.clicked() {
                        choose = Some((Format::Png, png.id));
                    }
                    let svg = ui.button(l.text("export_svg"));
                    if svg.clicked() {
                        choose = Some((Format::File(file_export::FileExport::Svg), svg.id));
                    }
                    ui.separator();
                    ui.label(l.text("report_hint"));
                    let pdf = ui.button(l.text("export_pdf"));
                    if pdf.clicked() {
                        choose = Some((Format::Pdf, pdf.id));
                    }
                });
                if self.document_export_busy() {
                    ui.spinner();
                    ui.label(l.text("document_export_working"));
                }
                if self.export_ui.svg_saved {
                    ui.label(l.text("svg_saved"));
                }
                if let Some(saved) = &self.export_ui.saved {
                    ui.label(
                        l.format(
                            "png_saved",
                            &[
                                ("width", &saved.width.to_string()),
                                ("height", &saved.height.to_string()),
                            ],
                        )
                        .unwrap(),
                    );
                    ui.label(
                        l.format(
                            "png_view",
                            &[(
                                "view",
                                l.text(if saved.diagram {
                                    "view_diagram"
                                } else {
                                    "view_icons"
                                }),
                            )],
                        )
                        .unwrap(),
                    );
                    if saved.clipped_texts > 0 {
                        ui.label(l.text("png_clipped_hint"));
                    }
                    ui.label(saved.path.file_name().unwrap_or_default().to_string_lossy())
                        .on_hover_text(saved.path.display().to_string());
                }
                if let Some(saved) = &self.export_ui.saved_pdf {
                    ui.label(format!(
                        "{} · {} {} · {} {}",
                        l.text("report_saved"),
                        saved.pages,
                        l.text("report_pages"),
                        saved.packet_rows,
                        l.text("report_packets")
                    ));
                    if saved.trace_partial {
                        ui.label(l.text("report_partial_trace"));
                    }
                    if saved.clipped_texts > 0 {
                        ui.label(l.text("png_clipped_hint"));
                    }
                    ui.label(saved.path.file_name().unwrap_or_default().to_string_lossy())
                        .on_hover_text(saved.path.display().to_string());
                }
                if let Some(error) = &self.export_ui.error {
                    ui.colored_label(Color32::LIGHT_RED, l.describe_error(error));
                }
            });
        self.export_ui.open = open;
        if !open && let Some(id) = self.export_ui.return_focus.take() {
            ctx.memory_mut(|memory| memory.request_focus(id));
        }
        if let Some((format, id)) = choose {
            self.choose_document_export(format);
            if self.export_ui.selecting {
                self.export_ui.restore_focus = Some(id);
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn begin_export_selection(
        &mut self,
        format: Format,
        pick: impl FnOnce() -> Option<PathBuf> + Send + 'static,
    ) -> Result<(), String> {
        self.file_export_ready()?;
        let origin = file_export::ExportOrigin::capture(self);
        self.export_ui.start("document-destination", move || {
            Ok(Outcome::Chosen(pick(), format, origin))
        })?;
        self.export_ui.file_kind = match format {
            Format::File(kind) => Some(kind),
            _ => None,
        };
        self.export_ui.selecting = true;
        Ok(())
    }

    pub(super) fn start_file_export(
        &mut self,
        path: PathBuf,
        kind: file_export::FileExport,
        write: impl FnOnce(&std::path::Path) -> Result<(), String> + Send + 'static,
    ) -> Result<(), String> {
        let origin = file_export::ExportOrigin::capture(self);
        let destination = path.clone();
        self.export_ui.start("sinesi-file-export", move || {
            write(&path)?;
            Ok(Outcome::FileWritten(kind, origin))
        })?;
        self.export_ui.destination = Some(destination);
        self.export_ui.file_kind = Some(kind);
        Ok(())
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn choose_document_export(&mut self, format: Format) {
        if self.document_export_busy() {
            return;
        }
        let filename = format.dialog().3;
        let result = match format {
            Format::Png => self.begin_png_export(filename.into()),
            Format::Pdf => self.begin_pdf_export(filename.into()),
            Format::File(kind) => self.begin_file_export(filename.into(), kind),
            Format::Diagnostic => Err("browser.native_only".into()),
        };
        if let Err(error) = result {
            if matches!(format, Format::File(_)) {
                self.set_file_export_error(error);
            } else {
                self.export_ui.error = Some(error);
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn choose_document_export(&mut self, format: Format) {
        if self.document_export_busy() {
            return;
        }
        let (key, filter, extension, filename) = format.dialog();
        let title = self.language.text(key).to_owned();
        if let Err(error) = self.begin_export_selection(format, move || {
            pollster::block_on(
                rfd::AsyncFileDialog::new()
                    .set_title(title)
                    .add_filter(filter, &[extension])
                    .set_file_name(filename)
                    .save_file(),
            )
            .map(|f| f.path().to_path_buf())
        }) {
            self.journal.record(TechnicalEvent::ExportFailed);
            if format == Format::Diagnostic {
                self.error = Some("diagnostic.export_failed".into());
            } else if matches!(format, Format::File(_)) {
                self.set_file_export_error(error);
            } else {
                self.export_ui.error = Some(error);
            }
        }
    }
}

pub(super) fn write_export(
    path: &std::path::Path,
    mime: &str,
    bytes: &[u8],
    runtime: bool,
) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = mime;
        if runtime {
            sns_project::atomic_write_runtime(path, bytes)
        } else {
            sns_project::atomic_write(path, bytes)
        }
        .map_err(|error| error.to_string())
    }
    #[cfg(target_arch = "wasm32")]
    {
        let maximum = if runtime {
            sns_project::MAX_RUNTIME_DOCUMENT_BYTES
        } else {
            sns_project::MAX_DOCUMENT_BYTES
        };
        if bytes.len() as u64 > maximum {
            return Err("resource.limit_exceeded".into());
        }
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("fs.invalid_path")?;
        host_browser::download(filename, mime, bytes)
    }
}

#[cfg(test)]
mod accessibility_tests {
    use super::*;
    use egui_kittest::{
        Harness,
        kittest::{NodeT as _, Queryable as _},
    };
    use std::time::{Duration, Instant};

    fn press(h: &mut Harness<'_, Workbench>, label: &str) {
        h.get_by_label(label).focus();
        h.step();
        assert!(
            h.get_by_label(label).accesskit_node().is_focused(),
            "{label}"
        );
        h.key_press(egui::Key::Enter);
        h.step();
    }

    #[test]
    fn keyboard_classroom_mission_trace_and_export_restore_focus_at_150_percent() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = Workbench::new().unwrap();
        let language = Language::Fr;
        app.choose_language(language);
        app.choose_representation(true);
        app.preferences_ui.display.scale_percent = 150;
        let mut h = Harness::builder()
            .with_size((1560., 1060.))
            .with_max_steps(60)
            .build_ui_state(|ui, app| app.show(ui), app);
        h.run();
        press(&mut h, language.text("missions"));
        let mission_label = format!("{} · Le câble oublié", language.text("mission_start"));
        press(&mut h, &mission_label);
        h.state_mut().wait_for_worker().unwrap();
        h.run();
        assert_eq!(
            h.query_all_by_label_contains(language.text("mission_todo"))
                .count(),
            2
        );
        let id = |value| Id::new(value).unwrap();
        h.state_mut()
            .commit_edit(Edit::Connect {
                a: id("switch-p2"),
                b: id("host-c-p0"),
            })
            .unwrap();
        h.key_press(egui::Key::F3);
        h.step();
        h.state_mut().wait_for_worker().unwrap();
        h.state_mut().worker.submit(Job::Command(Command::Ping {
            source: id("host-a"),
            destination: "192.168.1.4".into(),
            ttl: 64,
        }));
        h.state_mut().wait_for_worker().unwrap();
        for _ in 0..90 {
            if h.state()
                .trace()
                .iter()
                .any(|e| e.kind == "icmp.echo.reply")
            {
                break;
            }
            h.state_mut().worker.submit(Job::Step);
            h.state_mut().wait_for_worker().unwrap();
        }
        h.run();
        h.get_by_label(language.text("mission_complete"));
        let event = h
            .state()
            .trace()
            .iter()
            .find(|e| e.kind == "icmp.echo.requested")
            .unwrap()
            .clone();
        h.state_mut()
            .choose_level(sns_settings::display::Level::Expert);
        h.run();
        h.get_by_label(language.text("topology")).focus();
        h.step();
        h.key_press(egui::Key::Tab);
        h.step();
        assert!(
            h.get_by_label(language.text("exchanges"))
                .accesskit_node()
                .is_focused()
        );
        h.key_press(egui::Key::Enter);
        h.step();
        h.get_by_label(language.text("filter"))
            .set_text_value_accesskit(&event.kind);
        h.run();
        let sequence = event.sequence.0.to_string();
        press(&mut h, &sequence);
        h.get_by_label(&format!(
            "{} · {}",
            event.run_id.as_str(),
            event.event_id.as_str()
        ));
        #[cfg(feature = "ui-snapshots")]
        h.snapshot("t03-classe-clavier-trace-fr");

        press(&mut h, language.text("export_network"));
        h.run();
        h.get_by_label(language.text("export_pdf")).focus();
        h.step();
        let pdf_button = h.ctx.memory(|memory| memory.focused()).unwrap();
        let (release, wait) = mpsc::channel();
        let path = dir.path().join("cours-clavier.pdf");
        let selected = path.clone();
        h.state_mut()
            .begin_export_selection(Format::Pdf, move || {
                wait.recv().unwrap();
                Some(selected)
            })
            .unwrap();
        h.state_mut().export_ui.restore_focus = Some(pdf_button);
        h.step();
        h.get_by_label(language.text("document_export_working"));
        release.send(()).unwrap();
        let limit = Instant::now() + Duration::from_secs(10);
        while h.state().document_export_busy() {
            h.step();
            assert!(Instant::now() < limit);
            std::thread::sleep(Duration::from_millis(2));
        }
        h.step();
        assert!(
            h.get_by_label(language.text("export_pdf"))
                .accesskit_node()
                .is_focused()
        );
        assert!(h.state().pdf_export_receipt().unwrap().packet_rows > 0);
        assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF-"));
        h.get_by_label_contains(language.text("report_saved"));
        #[cfg(feature = "ui-snapshots")]
        h.snapshot("t03-classe-clavier-rapport-fr");
        h.key_press(egui::Key::Escape);
        h.step();
        assert!(h.query_by_label(language.text("export_pdf")).is_none());
        assert!(
            h.get_by_label(language.text("export_network"))
                .accesskit_node()
                .is_focused()
        );
        if let Some(output) = std::env::var_os("SNS_RECORD_T03") {
            std::fs::copy(path, output).unwrap();
        }
    }
}
