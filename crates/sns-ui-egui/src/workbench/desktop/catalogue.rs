//! Presentation of the built-in software on the selected host.
use super::*;
use crate::workbench::icons::Icon;
use sns_apps::HostView;

impl Workbench {
    pub(super) fn software_catalogue(&mut self, ui: &mut egui::Ui, host: &HostView) {
        let has_crypto = host
            .applications
            .iter()
            .any(|app| app.software == Software::CryptoWorkshop.id());
        let crypto = (self.expert() || has_crypto).then_some(Software::CryptoWorkshop);
        let (installed, available): (Vec<_>, Vec<_>) = Software::ALL
            .into_iter()
            .chain(crypto)
            .map(|software| {
                let app = host
                    .applications
                    .iter()
                    .find(|app| app.extension.is_none() && app.software == software.id());
                (software, app)
            })
            .partition(|(_, app)| app.is_some());

        for (heading, entries) in [
            ("software_installed", installed),
            ("software_available", available),
        ] {
            if entries.is_empty() {
                continue;
            }
            let width = ui.available_width();
            let columns = if width >= 1080. {
                3
            } else if width >= 700. {
                2
            } else {
                1
            };
            ui.add_space(6.);
            ui.strong(self.language.text(heading));
            let scope = ui.scope_id();
            for row in entries.chunks(columns) {
                ui.columns(columns, |cells| {
                    for (cell, &(software, app)) in cells.iter_mut().zip(row) {
                        let card = scope.with((&host.device, software.id()));
                        cell.scope_builder(egui::UiBuilder::new().scope_id(card), |ui| {
                            self.software_card(ui, &host.device, software, app)
                        });
                    }
                });
                ui.add_space(6.);
            }
        }
    }

    fn software_card(
        &mut self,
        ui: &mut egui::Ui,
        host: &Id,
        software: Software,
        app: Option<&AppView>,
    ) {
        let language = self.language;
        let name = language.text(software.label_key());
        let (icon, description) = presentation(software);
        egui::Frame::group(ui.style())
            .fill(ui.visuals().faint_bg_color)
            .inner_margin(10)
            .corner_radius(8.)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    icon.badge(ui);
                    ui.add(egui::Label::new(egui::RichText::new(name).strong()).wrap());
                });
                ui.add(egui::Label::new(language.text(description)).wrap());
                ui.add_space(4.);
                ui.horizontal_wrapped(|ui| {
                    if let Some(app) = app {
                        if software_action(ui, language, "open", name, software.available()) {
                            self.app_command(
                                host,
                                AppCommand::OpenView {
                                    application: app.id.clone(),
                                },
                            );
                        }
                        if software_action(ui, language, "uninstall", name, true) {
                            if self
                                .desktop
                                .drafts
                                .get(&(host.clone(), app.id.clone()))
                                .is_some_and(|draft| draft.dirty)
                            {
                                self.error = Some("application.unsaved_draft".into());
                            } else {
                                self.app_command(
                                    host,
                                    AppCommand::Uninstall {
                                        application: app.id.clone(),
                                    },
                                );
                            }
                        }
                        if app.running {
                            ui.label(language.text("active"));
                        }
                    } else if software_action(ui, language, "install", name, true) {
                        let application = self.next_application_id();
                        self.app_command(
                            host,
                            AppCommand::Install {
                                application,
                                software,
                            },
                        );
                    }
                    if !software.available() {
                        ui.label(format!(
                            "{} · J{}",
                            language.text("unavailable"),
                            software.milestone()
                        ));
                    }
                });
            });
    }
}

fn software_action(
    ui: &mut egui::Ui,
    language: Language,
    key: &str,
    name: &str,
    enabled: bool,
) -> bool {
    ui.push_id(key, |ui| {
        let action = language.text(key);
        let response = ui.add_enabled(enabled, egui::Button::new(action));
        let label = format!("{action} · {name}");
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &label));
        response.on_hover_text(label).clicked()
    })
    .inner
}

fn presentation(software: Software) -> (Icon, &'static str) {
    match software {
        Software::Terminal => (Icon::Terminal, "software_desc.terminal"),
        Software::FileExplorer => (Icon::Folder, "software_desc.file_explorer"),
        Software::TextEditor => (Icon::Document, "software_desc.text_editor"),
        Software::ImageViewer => (Icon::Image, "software_desc.image_viewer"),
        Software::Firewall => (Icon::Shield, "software_desc.firewall"),
        Software::DnsServer => (Icon::Globe, "software_desc.dns_server"),
        Software::TcpServer => (Icon::Server, "software_desc.tcp_server"),
        Software::TcpClient => (Icon::Exchange, "software_desc.tcp_client"),
        Software::WebServer => (Icon::Server, "software_desc.web_server"),
        Software::WebBrowser => (Icon::Browser, "software_desc.web_browser"),
        Software::MailServer => (Icon::MailServer, "software_desc.mail_server"),
        Software::MailClient => (Icon::Mail, "software_desc.mail_client"),
        Software::P2p => (Icon::Network, "software_desc.p2p"),
        Software::CryptoWorkshop => (Icon::Key, "software_desc.crypto_workshop"),
    }
}
