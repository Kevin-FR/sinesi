use super::*;
use std::net::Ipv4Addr;

fn endpoint(address: Ipv4Addr, port: Option<u16>) -> String {
    port.map_or_else(|| address.to_string(), |port| format!("{address}:{port}"))
}

impl Workbench {
    pub(super) fn conntrack_table(&mut self, ui: &mut egui::Ui) {
        if !self.worker.current()
            || self.mode != Mode::Simulation
            || !self.project().devices.iter().any(|device| {
                device
                    .network
                    .firewall
                    .as_ref()
                    .is_some_and(|config| config.enabled && config.stateful)
            })
        {
            return;
        }
        let language = self.language;
        let rows = self.worker.view.tracked_connections.clone();
        let mut selected = None;
        ui.heading(language.text("conntrack.table"));
        if rows.is_empty() {
            ui.label(language.text("conntrack.empty"));
        } else {
            egui_extras::TableBuilder::new(ui)
                .id_salt("conntrack-table")
                .max_scroll_height(250.)
                .striped(true)
                .columns(egui_extras::Column::auto(), 5)
                .column(egui_extras::Column::remainder())
                .header(22., |mut row| {
                    for key in [
                        "device",
                        "protocol",
                        "firewall_source",
                        "firewall_destination",
                        "conntrack.state",
                        "vlan.expiry",
                    ] {
                        row.col(|ui| {
                            ui.strong(language.text(key));
                        });
                    }
                })
                .body(|body| {
                    body.rows(22., rows.len(), |mut row| {
                        let connection = &rows[row.index()];
                        row.col(|ui| {
                            ui.label(connection.device.as_str());
                        });
                        row.col(|ui| {
                            ui.label(connection.protocol);
                        });
                        row.col(|ui| {
                            ui.monospace(endpoint(connection.source, connection.source_port));
                        });
                        row.col(|ui| {
                            ui.monospace(endpoint(
                                connection.destination,
                                connection.destination_port,
                            ));
                        });
                        row.col(|ui| {
                            let response = ui
                                .button(language.text(connection.phase))
                                .on_hover_text(language.text("stp.inspect_fact"));
                            response.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::Role::Button,
                                    true,
                                    format!(
                                        "{} · {} → {}",
                                        language.text(connection.phase),
                                        endpoint(connection.source, connection.source_port),
                                        endpoint(
                                            connection.destination,
                                            connection.destination_port
                                        ),
                                    ),
                                )
                            });
                            if response.clicked() {
                                selected =
                                    Some((connection.device.clone(), connection.id.0.to_string()));
                            }
                        });
                        row.col(|ui| {
                            ui.label(connection.expires_us.0.to_string());
                        });
                    })
                });
        }
        if let Some((device, connection)) = selected
            && let Some(event) = self
                .trace()
                .iter()
                .rev()
                .find(|event| {
                    event.kind == "conntrack.verdict"
                        && event.device_id == device
                        && event.payload.get("connection").and_then(|id| id.as_str())
                            == Some(connection.as_str())
                })
                .map(|event| event.event_id.clone())
            && let Err(error) = self.open_story_fact(&event)
        {
            self.error = Some(error.to_string());
        }
        ui.separator();
    }
}
