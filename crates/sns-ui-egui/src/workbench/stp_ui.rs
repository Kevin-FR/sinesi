use super::*;
use sns_protocols::{PortRole, PortState};
use std::collections::BTreeMap;

pub(super) fn state_key(state: PortState) -> &'static str {
    match state {
        PortState::Disabled => "stp.state.disabled",
        PortState::Blocking => "stp.state.blocking",
        PortState::Listening => "stp.state.listening",
        PortState::Discarding => "stp.state.discarding",
        PortState::Learning => "stp.state.learning",
        PortState::Forwarding => "stp.state.forwarding",
    }
}

fn role_key(role: PortRole) -> &'static str {
    match role {
        PortRole::Disabled => "stp.role.disabled",
        PortRole::Blocked => "stp.role.blocked",
        PortRole::Alternate => "stp.role.alternate",
        PortRole::Root => "stp.role.root",
        PortRole::Designated => "stp.role.designated",
    }
}

pub(super) struct StpDraft {
    enabled: bool,
    rapid: bool,
    loop_demo: bool,
    edge_ports: BTreeSet<Id>,
    timers: StpTimers,
    priority: u16,
    costs: std::collections::BTreeMap<Id, u16>,
}
impl StpDraft {
    fn new(device: &Device, switching: &SwitchingConfig) -> Self {
        let stp = switching.stp.as_ref();
        Self {
            enabled: stp.is_some(),
            rapid: stp.is_some_and(|stp| stp.rapid),
            loop_demo: switching.loop_demo,
            edge_ports: stp.map(|stp| stp.edge_ports.clone()).unwrap_or_default(),
            timers: stp.map(|config| config.timers).unwrap_or_default(),
            priority: stp.map_or(32768, |config| config.priority(&device.id)),
            costs: device
                .interfaces
                .iter()
                .filter(|port| port.medium == Medium::Ethernet)
                .map(|port| {
                    (
                        port.id.clone(),
                        switching.port(&port.id).cloned().unwrap_or_default().cost,
                    )
                })
                .collect(),
        }
    }

    fn apply(&self, device: &Id, configuration: &mut SwitchingConfig) {
        configuration.loop_demo = self.loop_demo && !self.enabled;
        if self.enabled {
            let stp = configuration.stp.get_or_insert_with(Default::default);
            stp.timers = self.timers;
            stp.rapid = self.rapid;
            stp.edge_ports = if self.rapid {
                self.edge_ports.clone()
            } else {
                BTreeSet::new()
            };
            if self.priority == 32768 {
                stp.priorities.remove(device);
            } else {
                stp.priorities.insert(device.clone(), self.priority);
            }
            for (id, cost) in &self.costs {
                let port = configuration.ports.entry(id.clone()).or_default();
                port.cost = *cost;
                if port == &SwitchPortConfig::default() {
                    configuration.ports.remove(id);
                }
            }
        } else {
            configuration.stp = None;
        }
    }
}

impl Workbench {
    pub(super) fn stp_marker(&mut self, ui: &mut egui::Ui, segments: &[(Id, Pos2, Pos2)]) {
        if self.mode != Mode::Simulation || !self.worker.current() {
            return;
        }
        let ports = self.worker.view.stp.clone();
        let blocked: BTreeMap<_, _> = ports
            .iter()
            .filter(|port| matches!(port.role, PortRole::Blocked | PortRole::Alternate))
            .map(|port| (&port.interface, port.role))
            .collect();
        if blocked.is_empty() {
            return;
        }
        let language = self.language;
        let mut selected = None;
        for (link, a, b) in segments {
            let Some(link) = self
                .project()
                .links
                .iter()
                .find(|candidate| &candidate.id == link)
            else {
                continue;
            };
            for (port, fraction) in link.endpoints.iter().zip([0.30, 0.70]) {
                let Some(role) = blocked.get(port) else {
                    continue;
                };
                let rect = Rect::from_center_size(
                    a.lerp(*b, fraction) + Vec2::new(0., 15.),
                    Vec2::splat(24.),
                );
                if !ui.clip_rect().contains_rect(rect) {
                    continue;
                }
                let label = format!("{} · {}", port.as_str(), language.text(role_key(*role)));
                let response = ui
                    .push_id(("blocked-marker", port), |ui| {
                        ui.put(
                            rect,
                            egui::Button::new(egui::RichText::new("⊘").color(Color32::WHITE))
                                .fill(Color32::from_rgb(140, 49, 37)),
                        )
                    })
                    .inner;
                response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                if response.on_hover_text(label).clicked() {
                    selected = self
                        .trace()
                        .iter()
                        .rev()
                        .find(|event| {
                            event.kind == "stp.port_state"
                                && crate::traffic::interface(event) == port.as_str()
                        })
                        .map(|event| event.event_id.clone());
                }
            }
        }
        if let Some(event) = selected
            && let Err(error) = self.open_story_fact(&event)
        {
            self.error = Some(error.to_string());
        }
    }

    pub(super) fn switch_stp_inspector(&mut self, ui: &mut egui::Ui, device: &Device) {
        if !self.expert() || device.kind != DeviceKind::Switch {
            return;
        }
        let language = self.language;
        egui::CollapsingHeader::new(language.text("stp.configure"))
            .id_salt(("stp-inspector", &device.id))
            .show(ui, |ui| {
                let mut configuration = self.project().switching.clone().unwrap_or_default();
                let mut draft = self
                    .stp_draft
                    .take()
                    .unwrap_or_else(|| StpDraft::new(device, &configuration));
                ui.add_enabled_ui(
                    self.mode == Mode::Design && !self.worker.pending_commands(),
                    |ui| {
                        if ui
                            .checkbox(&mut draft.enabled, language.text("stp.enable"))
                            .changed()
                            && draft.enabled
                        {
                            draft.loop_demo = false;
                        }
                        if !draft.enabled {
                            ui.checkbox(&mut draft.loop_demo, language.text("switch.demo"));
                        }
                        if draft.enabled {
                            ui.checkbox(&mut draft.rapid, language.text("stp.enable_rstp"));
                            ui.horizontal_wrapped(|ui| {
                                if ui.button(language.text("stp.standard")).clicked() {
                                    draft.timers = StpTimers::default();
                                }
                                if ui.button(language.text("stp.rapid")).clicked() {
                                    draft.timers = StpTimers::RAPID;
                                }
                            });
                            for (key, value, range) in [
                                ("stp.hello", &mut draft.timers.hello_s, 1..=10),
                                ("stp.max_age", &mut draft.timers.max_age_s, 6..=40),
                                (
                                    "stp.forward_delay",
                                    &mut draft.timers.forward_delay_s,
                                    4..=30,
                                ),
                            ] {
                                let label = ui.label(language.text(key));
                                ui.add(egui::DragValue::new(value).range(range))
                                    .labelled_by(label.id);
                            }
                            let label = ui.label(language.text("stp.priority"));
                            ui.add(egui::DragValue::new(&mut draft.priority).range(0..=61440))
                                .labelled_by(label.id);
                            for (port, cost) in &mut draft.costs {
                                let label = ui.label(format!(
                                    "{} · {}",
                                    language.text("stp.cost"),
                                    port.as_str()
                                ));
                                ui.add(egui::DragValue::new(cost).range(1..=65535))
                                    .labelled_by(label.id);
                                if draft.rapid
                                    && SpanningTreeConfig::edge_eligible(self.project(), port)
                                {
                                    let mut edge = draft.edge_ports.contains(port);
                                    if ui
                                        .checkbox(
                                            &mut edge,
                                            format!(
                                                "{} · {}",
                                                language.text("stp.edge"),
                                                port.as_str()
                                            ),
                                        )
                                        .changed()
                                    {
                                        if edge {
                                            draft.edge_ports.insert(port.clone());
                                        } else {
                                            draft.edge_ports.remove(port);
                                        }
                                    }
                                }
                            }
                        }
                        if ui.button(language.text("stp.apply")).clicked() {
                            draft.apply(&device.id, &mut configuration);
                            self.apply(Edit::ConfigureSwitching(configuration));
                        }
                    },
                );
                self.stp_draft = Some(draft);
            });
    }

    pub(super) fn stp_table(&mut self, ui: &mut egui::Ui) {
        if !self.expert() || !self.worker.current() || self.worker.view.stp.is_empty() {
            return;
        }
        let language = self.language;
        let ports = self.worker.view.stp.clone();
        let mut requested = None;
        ui.heading(language.text("stp.table"));
        if let Some(tree) = self
            .project()
            .switching
            .as_ref()
            .and_then(|configuration| configuration.stp.as_ref())
        {
            if tree.rapid {
                ui.label("RSTP (802.1w)");
            }
            ui.label(
                language
                    .format(
                        "stp.timers",
                        &[
                            ("hello", &tree.timers.hello_s.to_string()),
                            ("age", &tree.timers.max_age_s.to_string()),
                            ("delay", &tree.timers.forward_delay_s.to_string()),
                        ],
                    )
                    .unwrap(),
            );
        }
        egui::ScrollArea::vertical()
            .id_salt("stp-state")
            .max_height(255.)
            .show(ui, |ui| {
                for port in ports.iter() {
                    ui.horizontal_wrapped(|ui| {
                        ui.monospace(port.device.as_str());
                        if ui
                            .button(port.interface.as_str())
                            .on_hover_text(language.text("stp.inspect_fact"))
                            .clicked()
                        {
                            requested = Some(port.interface.clone());
                        }
                        ui.label(language.text(role_key(port.role)));
                        ui.label(language.text(state_key(port.state)));
                        if port.edge {
                            ui.label(language.text("stp.edge"));
                        }
                        ui.label(
                            language
                                .format(
                                    "stp.root_cost",
                                    &[
                                        ("bridge", &port.bridge.to_string()),
                                        ("root", &port.root.to_string()),
                                        ("cost", &port.root_cost.to_string()),
                                    ],
                                )
                                .unwrap(),
                        );
                        if let Some(next) = port.transition_us {
                            ui.label(
                                language
                                    .format(
                                        "stp.remaining",
                                        &[("time", &next.0.saturating_sub(self.now()).to_string())],
                                    )
                                    .unwrap(),
                            );
                        }
                    });
                }
            });
        if let Some(port) = requested
            && let Some(id) = self
                .trace()
                .iter()
                .rev()
                .find(|event| {
                    event.kind == "stp.port_state"
                        && crate::traffic::interface(event) == port.as_str()
                })
                .map(|event| event.event_id.clone())
            && let Err(error) = self.open_story_fact(&id)
        {
            self.error = Some(error.to_string());
        }
        ui.separator();
    }
}
