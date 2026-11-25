//! Custom applications use the existing simulated host catalogue transactions.
use super::super::extensions::capability_key;
use super::*;
use sns_apps::HostView;

impl Workbench {
    pub(super) fn extension_software(&mut self, ui: &mut egui::Ui, host: &HostView) {
        let l = self.language;
        for entry in self.extension_catalogue().to_vec() {
            ui.push_id(entry.id.as_str(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(&entry.label).on_hover_text(entry.id.as_str());
                    if entry.supported {
                        for &capability in &entry.capabilities {
                            ui.small(l.text(capability_key(capability)));
                        }
                    } else {
                        ui.label(l.text("unavailable"));
                    }
                    if let Some(app) = host
                        .applications
                        .iter()
                        .find(|app| app.extension.as_ref() == Some(&entry.id))
                    {
                        let active = app.extension_active;
                        ui.label(l.text(if active {
                            "extension_enabled"
                        } else {
                            "extension_disabled"
                        }));
                        if ui
                            .add_enabled(
                                entry.supported || active,
                                egui::Button::new(format!(
                                    "{} · {}",
                                    l.text(if active {
                                        "extension_deactivate"
                                    } else {
                                        "extension_activate"
                                    }),
                                    entry.label,
                                )),
                            )
                            .clicked()
                        {
                            self.app_command(
                                &host.device,
                                AppCommand::SetExtensionActive {
                                    application: app.id.clone(),
                                    active: !active,
                                },
                            );
                        }
                        if ui
                            .button(format!("{} · {}", l.text("open"), entry.label))
                            .clicked()
                        {
                            self.app_command(
                                &host.device,
                                AppCommand::OpenView {
                                    application: app.id.clone(),
                                },
                            );
                        }
                        if ui
                            .button(format!("{} · {}", l.text("uninstall"), entry.label))
                            .clicked()
                        {
                            if self
                                .desktop
                                .drafts
                                .get(&(host.device.clone(), app.id.clone()))
                                .is_some_and(|d| d.dirty)
                            {
                                self.error = Some("application.unsaved_draft".into());
                            } else {
                                self.app_command(
                                    &host.device,
                                    AppCommand::Uninstall {
                                        application: app.id.clone(),
                                    },
                                );
                            }
                        }
                    } else if ui
                        .add_enabled(
                            entry.supported,
                            egui::Button::new(format!("{} · {}", l.text("install"), entry.label,)),
                        )
                        .clicked()
                    {
                        let application = self.next_application_id();
                        self.app_command(
                            &host.device,
                            AppCommand::InstallExtension {
                                application,
                                extension: entry.id.clone(),
                            },
                        );
                    }
                })
            });
        }
    }
}
