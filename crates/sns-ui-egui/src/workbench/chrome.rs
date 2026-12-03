//! Workbench chrome responsibilities.
use super::*;
use icons::Icon;

impl Workbench {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let closing =
            ui.input(|input| input.viewport().close_requested()) || self.session_ui.close_requested;
        let interactive = self.show_workbench(ui) && !closing;
        if !ui.ctx().embed_viewports() {
            self.host_desktop_windows(ui.ctx(), interactive);
        }
        if interactive {
            self.poll_host_file_import(ui.ctx());
        }
    }

    fn show_workbench(&mut self, ui: &mut egui::Ui) -> bool {
        annotations::install_fonts(ui.ctx());
        self.apply_display_style(ui.ctx());
        self.poll_preferences(ui.ctx());
        self.poll_document_export(ui.ctx());
        self.poll_session(ui.ctx());
        if ui.input(|i| i.viewport().close_requested())
            || self.session_ui.close_requested
            || self.close_confirmed
            || matches!(self.pending, Some(Replacement::Close))
        {
            self.document_load = None;
        }
        if ui.input(|i| i.viewport().close_requested())
            && (self.session_enabled()
                || self.document_export_busy()
                || self.preferences_busy()
                || self.project_save_busy())
            && !self.close_confirmed
        {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.session_ui.close_requested = true;
        }
        if self.session_ui.loading {
            ui.spinner();
            ui.label(self.language.text("session_saving"));
            return false;
        }
        self.worker.attach_context(ui.ctx());
        if self.export_selection_busy() {
            egui::Frame::central_panel(ui.style()).show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(self.language.text("document_export_working"));
                });
            });
            return false;
        }
        self.poll_project_save(ui.ctx());
        #[cfg(not(target_arch = "wasm32"))]
        if !self.project_save_busy() && self.document_load.is_none() {
            self.poll_collaboration(ui.ctx());
        }
        if self.project_save_busy() {
            egui::Frame::central_panel(ui.style()).show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(self.language.text("document_saving"));
                });
            });
            return false;
        }
        self.poll_document_load(ui.ctx());
        if self.document_load.is_some() {
            ui.spinner();
            ui.label(self.language.text("document_opening"));
            return false;
        }
        self.poll_runtime(ui.ctx());
        if self.runtime_busy() {
            ui.spinner();
            ui.label(self.language.text("runtime_working"));
            return false;
        }
        self.runtime_window(ui.ctx());
        self.poll_import(ui.ctx());
        let language = self.language;
        if self.import_ui.receiver.is_some() {
            ui.spinner();
            ui.label(language.text("import_working"));
            return false;
        }
        self.import_window(ui.ctx());
        #[cfg(not(target_arch = "wasm32"))]
        self.collaboration_window(ui.ctx());
        self.document_export_window(ui.ctx());
        self.worker.attach_context(ui.ctx());
        self.worker.poll();
        let failed = self.worker.view.error.is_some();
        if failed && !self.simulation_error_visible {
            self.journal.record(TechnicalEvent::SimulationFailed);
        }
        self.simulation_error_visible = failed;
        self.sync_applications();
        #[cfg(target_arch = "wasm32")]
        self.poll_browser_recovery(ui.ctx());
        if self.close_confirmed {
            if self.session_close_ready(ui.ctx()) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ui.spinner();
                ui.label(self.language.text("session_saving"));
            }
            return false;
        }
        self.link_conditions_window(ui.ctx());
        self.update_activity(ui.ctx());
        if (ui.input(|i| i.viewport().close_requested()) || self.session_ui.close_requested)
            && !self.close_confirmed
        {
            self.session_ui.close_requested = false;
            if self.editor.dirty() || self.desktop.dirty() || self.worker.pending_commands() {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.pending = Some(Replacement::Close);
            } else if self.session_enabled()
                || self.document_export_busy()
                || self.preferences_busy()
            {
                self.close_confirmed = true;
            }
        }
        if self.pending.is_none() {
            self.shortcuts(ui.ctx());
        }
        egui::Frame::central_panel(ui.style()).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            self.header(ui);
            #[cfg(target_arch = "wasm32")]
            if self.browser_recovery.recovered {
                ui.label(language.text("browser.draft_recovered"));
            }
            self.hint_strip(ui);
            self.update_mission();
            self.mission_card(ui);
            if self.mode == Mode::Simulation {
                self.simulation_bar(ui);
            }
            let light = !ui.visuals().dark_mode;
            ui.horizontal_wrapped(|ui| {
                for (page, key, icon) in [
                    (Page::Topology, "topology", Icon::Network),
                    (Page::Trace, "exchanges", Icon::Exchange),
                    (Page::Tables, "tables", Icon::Table),
                    (Page::Desktop, "desktop", Icon::Desktop),
                ] {
                    let active = self.page == page;
                    let button =
                        egui::Button::selectable(active, (icon.atom(), language.text(key)));
                    let button = if light {
                        button
                            .min_size(Vec2::new(0., 30.))
                            .frame_when_inactive(active)
                    } else {
                        button
                    };
                    let tab = ui.add(button);
                    if light && active {
                        let rect = tab.rect.shrink2(Vec2::new(8., 2.));
                        ui.painter().hline(
                            rect.x_range(),
                            rect.bottom(),
                            Stroke::new(2., theme::LIGHT_ACCENT),
                        );
                    }
                    if tab.clicked() {
                        self.page = page;
                    }
                }
            });
            if let Some(error) = self.error.as_ref().or(self.worker.view.error.as_ref()) {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        theme::error(ui),
                        language
                            .format("error", &[("message", &language.describe_error(error))])
                            .unwrap(),
                    );
                });
            }
            if let Some(error) = &self.settings_error {
                ui.label(
                    language
                        .format(
                            "settings_error",
                            &[("error", &language.describe_error(error))],
                        )
                        .unwrap(),
                );
            }
            ui.separator();
            self.desktop.top = ui.cursor().top();
            if self.page == Page::Trace {
                self.trace_ui(ui);
            } else if self.page == Page::Desktop {
                self.desktop_ui(ui);
            } else if self.page == Page::Tables {
                self.vlan_sat_table(ui);
                self.stp_table(ui);
                self.conntrack_table(ui);
                egui::ScrollArea::both().show(ui, |ui| {
                    if self.expert()
                        && self.worker.current()
                        && self
                            .project()
                            .devices
                            .iter()
                            .flat_map(|device| &device.interfaces)
                            .any(|nic| nic.ipv6.is_some())
                    {
                        super::ipv6_ui::show_cache(ui, language, &self.worker.view.neighbors);
                        ui.separator();
                    }
                    ui.monospace(&self.worker.view.tables);
                });
            } else {
                self.topology_layout(ui);
            }
        });
        if ui.ctx().embed_viewports() {
            self.host_desktop_windows(ui.ctx(), true);
        }
        self.application_windows(ui.ctx());
        self.extensions_window(ui.ctx());
        self.journey_window(ui.ctx());
        self.session_window(ui.ctx());
        self.help_window(ui.ctx());
        self.missions_window(ui.ctx());
        self.preferences_window(ui.ctx());
        self.configuration_window(ui.ctx());
        if self.close_confirmed && self.session_close_ready(ui.ctx()) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if let Some(action) = self.pending {
            egui::Modal::new(ui.scope_id().with("unsaved-project")).show(ui.ctx(), |ui| {
                ui.heading(language.text("unsaved_title"));
                ui.label(language.text("unsaved_prompt"));
                if ui
                    .add_enabled(
                        !self.desktop.dirty(),
                        egui::Button::new(language.text("save_continue")),
                    )
                    .clicked()
                {
                    self.save_then(false, Some(action));
                }
                if ui.button(language.text("discard")).clicked() {
                    if matches!(action, Replacement::Close) {
                        self.session_ui.discard_on_close = true;
                    }
                    self.pending = None;
                    self.replace_now(action);
                }
                if matches!(action, Replacement::Close)
                    && self.session_enabled()
                    && ui.button(language.text("session_keep_and_close")).clicked()
                {
                    self.pending = None;
                    self.session_ui.discard_on_close = false;
                    self.close_confirmed = true;
                }
                if ui.button(language.text("continue_editing")).clicked() {
                    self.pending = None;
                }
            });
        }
        if !self.close_confirmed {
            self.tick_session(ui.ctx());
        }
        if self.document_load.is_some() || self.project_save_busy() {
            ui.ctx().request_repaint();
        }
        !self.close_confirmed
            && self.pending.is_none()
            && self.document_load.is_none()
            && !self.project_save_busy()
    }
    pub fn request_close(&mut self) {
        self.replace(Replacement::Close);
    }
}
