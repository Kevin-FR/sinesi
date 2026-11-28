//! VLAN editing submits a topology transaction. The canvas and table read
//! the saved configuration and the worker's projection.
use super::*;

pub(super) struct VlanDraft {
    port: Id,
    trunk: bool,
    access: String,
    native: String,
    allowed: String,
}

impl VlanDraft {
    fn new(port: Id, configuration: &SwitchingConfig) -> Self {
        let mut draft = Self {
            port,
            trunk: false,
            access: "1".into(),
            native: "1".into(),
            allowed: "1".into(),
        };
        match configuration.port(&draft.port).map(|port| &port.vlan) {
            Some(VlanPort::Access { vid }) => draft.access = vid.to_string(),
            Some(VlanPort::Trunk { allowed, native }) => {
                draft.trunk = true;
                draft.native = native.to_string();
                draft.allowed = allowed
                    .iter()
                    .map(u16::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
            }
            None => {}
        }
        draft
    }

    fn mode(&self) -> Result<VlanPort, Diagnostic> {
        let invalid = || Diagnostic::new("validation.invalid_vlan", self.port.as_str());
        let number = |value: &str| value.trim().parse::<u16>().map_err(|_| invalid());
        if self.trunk {
            Ok(VlanPort::Trunk {
                allowed: self
                    .allowed
                    .split(',')
                    .map(number)
                    .collect::<Result<Vec<_>, _>>()?,
                native: number(&self.native)?,
            })
        } else {
            Ok(VlanPort::Access {
                vid: number(&self.access)?,
            })
        }
    }
}

impl Workbench {
    pub(super) fn extended_switching_inspector(&mut self, ui: &mut egui::Ui, device: &Device) {
        if !self.expert()
            || !matches!(device.kind, DeviceKind::Router | DeviceKind::Modem)
            || cfg!(target_arch = "wasm32") && device.kind == DeviceKind::Modem
        {
            return;
        }
        let l = self.language;
        let title = if device.kind == DeviceKind::Router {
            "vlan.router_subinterfaces"
        } else {
            "vlan.tagged_bridge"
        };
        egui::CollapsingHeader::new(l.text(title))
            .id_salt(("switching-extended", &device.id))
            .show(ui, |ui| {
                ui.add_enabled_ui(
                    self.mode == Mode::Design && !self.worker.pending_commands(),
                    |ui| {
                        let mut config = self.project().switching.clone().unwrap_or_default();
                        if device.kind == DeviceKind::Modem {
                            let mut enabled = config.tagged_modems.contains(&device.id);
                            if ui
                                .checkbox(&mut enabled, l.text("vlan.bridge_enable"))
                                .changed()
                            {
                                if enabled {
                                    config.tagged_modems.insert(device.id.clone());
                                } else {
                                    config.tagged_modems.remove(&device.id);
                                }
                                self.apply(Edit::ConfigureSwitching(config));
                            }
                            return;
                        }
                        let ports: Vec<_> = device
                            .interfaces
                            .iter()
                            .filter(|nic| nic.medium == Medium::Ethernet)
                            .map(|nic| &nic.id)
                            .collect();
                        let logical: Vec<_> = device
                            .interfaces
                            .iter()
                            .filter(|nic| {
                                nic.medium == Medium::Ethernet
                                    && nic.ipv6.is_none()
                                    && matches!(nic.ipv4, Some(Ipv4Config::Static { .. }))
                                    && !self
                                        .project()
                                        .links
                                        .iter()
                                        .any(|link| link.endpoints.contains(&nic.id))
                                    && !config
                                        .router_subinterfaces
                                        .values()
                                        .any(|subinterface| subinterface.parent == nic.id)
                            })
                            .map(|nic| &nic.id)
                            .collect();
                        let Some(first) = logical.first() else {
                            ui.label(l.text("vlan.router_requires_ipv4"));
                            return;
                        };
                        let id = ui.scope_id().with((
                            "router-vlan-draft",
                            &self.project().project_id,
                            self.editor.revision(),
                            self.worker.epoch,
                        ));
                        let stored: Option<(Id, Option<Id>, u16)> =
                            ui.data(|data| data.get_temp(id));
                        let mut selected = stored
                            .as_ref()
                            .map(|draft| &draft.0)
                            .filter(|port| logical.contains(port))
                            .unwrap_or(first)
                            .clone();
                        let label = ui.label(l.text("vlan.logical_interface"));
                        egui::ComboBox::from_id_salt("vlan-logical")
                            .selected_text(selected.as_str())
                            .show_ui(ui, |ui| {
                                for port in &logical {
                                    ui.selectable_value(
                                        &mut selected,
                                        (*port).clone(),
                                        port.as_str(),
                                    );
                                }
                            })
                            .response
                            .labelled_by(label.id);
                        let physical: Vec<_> = ports
                            .into_iter()
                            .filter(|port| {
                                **port != selected
                                    && !config.router_subinterfaces.contains_key(*port)
                            })
                            .collect();
                        let saved = config.router_subinterfaces.get(&selected);
                        let (mut parent, mut vid) = stored
                            .filter(|draft| draft.0 == selected)
                            .map(|(_, parent, vid)| (parent, vid))
                            .unwrap_or_else(|| {
                                (
                                    saved
                                        .map(|sub| sub.parent.clone())
                                        .or_else(|| physical.first().map(|port| (*port).clone())),
                                    saved.map_or(1, |sub| sub.vid),
                                )
                            });
                        if parent.as_ref().is_none_or(|port| !physical.contains(&port)) {
                            parent = physical.first().map(|port| (*port).clone());
                        }
                        let label = ui.label(l.text("vlan.physical_interface"));
                        egui::ComboBox::from_id_salt("vlan-physical")
                            .selected_text(parent.as_ref().map_or("—", Id::as_str))
                            .show_ui(ui, |ui| {
                                for port in physical {
                                    ui.selectable_value(
                                        &mut parent,
                                        Some(port.clone()),
                                        port.as_str(),
                                    );
                                }
                            })
                            .response
                            .labelled_by(label.id);
                        let label = ui.label(l.text("vlan.vid"));
                        ui.add(egui::DragValue::new(&mut vid).range(1..=4094))
                            .labelled_by(label.id);
                        ui.data_mut(|data| {
                            data.insert_temp(id, (selected.clone(), parent.clone(), vid))
                        });
                        if ui
                            .add_enabled(parent.is_some(), egui::Button::new(l.text("vlan.apply")))
                            .clicked()
                            && let Some(parent) = parent
                        {
                            config
                                .router_subinterfaces
                                .insert(selected.clone(), RouterSubinterface { parent, vid });
                            self.apply(Edit::ConfigureSwitching(config));
                        } else if ui
                            .add_enabled(
                                saved.is_some(),
                                egui::Button::new(l.text("vlan.remove_subinterface")),
                            )
                            .clicked()
                        {
                            config.router_subinterfaces.remove(&selected);
                            self.apply(Edit::ConfigureSwitching(config));
                        }
                    },
                );
            });
    }

    pub(super) fn vlan_sat_table(&mut self, ui: &mut egui::Ui) {
        if !self.expert()
            || self
                .project()
                .switching
                .as_ref()
                .is_none_or(|config| !config.uses_vlan())
        {
            return;
        }
        let language = self.language;
        let entries: &[worker::VlanSatRow] = if self.worker.current() {
            &self.worker.view.vlan_sat
        } else {
            &[]
        };
        let mut inspect = None;
        ui.heading(language.text("vlan.sat"));
        egui_extras::TableBuilder::new(ui)
            .id_salt("vlan-sat")
            .max_scroll_height(250.)
            .striped(true)
            .columns(egui_extras::Column::auto().at_least(58.), 4)
            .column(egui_extras::Column::remainder())
            .header(23., |mut row| {
                for key in [
                    "switch",
                    "vlan.vid",
                    "mac_address",
                    "interface_label",
                    "vlan.expiry",
                ] {
                    row.col(|ui| {
                        ui.strong(language.text(key));
                    });
                }
            })
            .body(|body| {
                body.rows(22., entries.len(), |mut row| {
                    let entry = &entries[row.index()];
                    row.col(|ui| {
                        ui.label(entry.device.as_str());
                    });
                    row.col(|ui| {
                        let button = ui
                            .button(entry.vlan.to_string())
                            .on_hover_text(language.text("vlan.trace"));
                        button.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                true,
                                format!(
                                    "{} · VLAN {} · {}",
                                    entry.device.as_str(),
                                    entry.vlan,
                                    entry.mac
                                ),
                            )
                        });
                        if button.clicked() {
                            inspect = Some((entry.device.clone(), entry.vlan));
                        }
                    });
                    row.col(|ui| {
                        ui.monospace(&entry.mac);
                    });
                    row.col(|ui| {
                        ui.monospace(entry.interface.as_str());
                    });
                    row.col(|ui| {
                        ui.label(entry.expires.0.to_string());
                    });
                })
            });
        if let Some((device, vlan)) = inspect {
            self.traffic.query.device = Some(device);
            self.traffic.query.vlan = Some(vlan);
            self.page = Page::Trace;
        }
        ui.separator();
    }

    pub(super) fn switch_vlan_inspector(&mut self, ui: &mut egui::Ui, device: &Device) {
        if device.kind != DeviceKind::Switch || !self.expert() {
            return;
        }
        let Some(first) = device
            .interfaces
            .iter()
            .find(|port| port.medium == Medium::Ethernet)
        else {
            return;
        };
        let language = self.language;
        egui::CollapsingHeader::new(language.text("vlan.configure"))
            .id_salt(("vlan-inspector", &device.id))
            .show(ui, |ui| {
                let mut config = self.project().switching.clone().unwrap_or_default();
                let mut draft = self
                    .vlan_draft
                    .take()
                    .unwrap_or_else(|| VlanDraft::new(first.id.clone(), &config));
                let port_label = ui.label(language.text("interface_label"));
                let mut port = draft.port.clone();
                egui::ComboBox::from_id_salt(("vlan-port", &device.id))
                    .selected_text(port.as_str())
                    .show_ui(ui, |ui| {
                        for nic in device
                            .interfaces
                            .iter()
                            .filter(|nic| nic.medium == Medium::Ethernet)
                        {
                            ui.selectable_value(&mut port, nic.id.clone(), nic.id.as_str());
                        }
                    })
                    .response
                    .labelled_by(port_label.id);
                if draft.port != port {
                    draft = VlanDraft::new(port, &config);
                }
                if let Some((peer, native, peer_native)) =
                    config.native_mismatch(self.project(), &draft.port)
                {
                    ui.colored_label(
                        Color32::LIGHT_YELLOW,
                        language
                            .format(
                                "vlan.native_warning",
                                &[
                                    ("peer", peer.as_str()),
                                    ("local", &native.to_string()),
                                    ("remote", &peer_native.to_string()),
                                ],
                            )
                            .unwrap(),
                    );
                }
                ui.add_enabled_ui(
                    self.mode == Mode::Design && !self.worker.pending_commands(),
                    |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.radio_value(&mut draft.trunk, false, language.text("vlan.access"));
                            ui.radio_value(&mut draft.trunk, true, language.text("vlan.trunk"));
                        });
                        if draft.trunk {
                            field(ui, language.text("vlan.allowed"), &mut draft.allowed, 800);
                            field(ui, language.text("vlan.native"), &mut draft.native, 5);
                        } else {
                            field(ui, language.text("vlan.vid"), &mut draft.access, 5);
                        }
                        if ui.button(language.text("vlan.apply")).clicked() {
                            match draft.mode() {
                                Ok(mode) => {
                                    let port = config.ports.entry(draft.port.clone()).or_default();
                                    port.vlan = mode;
                                    if *port == SwitchPortConfig::default() {
                                        config.ports.remove(&draft.port);
                                    }
                                    self.apply(Edit::ConfigureSwitching(config));
                                }
                                Err(error) => self.error = Some(error.to_string()),
                            }
                        }
                    },
                );
                self.vlan_draft = Some(draft);
            });
    }

    pub(super) fn vlan_markers(
        &self,
        ui: &mut egui::Ui,
        segments: &[(Id, Pos2, Pos2)],
    ) -> Option<Id> {
        let project = self.project();
        let config = project
            .switching
            .as_ref()
            .filter(|config| config.uses_vlan())?;
        let mut selected = None;
        for (id, a, b) in segments {
            let Some(link) = project.links.iter().find(|link| &link.id == id) else {
                continue;
            };
            if a.distance(*b) < 90. {
                continue;
            }
            for (port, fraction) in link.endpoints.iter().zip([0.30, 0.70]) {
                let Some(device) = project
                    .device_for_interface(port)
                    .filter(|d| d.kind == DeviceKind::Switch)
                else {
                    continue;
                };
                let (badge, detail) = match config.port(port).map(|config| &config.vlan) {
                    Some(VlanPort::Trunk { native, .. }) => {
                        (format!("T · {native}"), self.language.text("vlan.trunk"))
                    }
                    Some(VlanPort::Access { vid }) => {
                        (format!("VLAN {vid}"), self.language.text("vlan.access"))
                    }
                    None => ("VLAN 1".to_owned(), self.language.text("vlan.access")),
                };
                let bounds = Rect::from_center_size(
                    a.lerp(*b, fraction) - Vec2::new(0., 14.),
                    Vec2::new(72., 20.),
                );
                if !ui.clip_rect().contains_rect(bounds) {
                    continue;
                }
                let label = format!("{port} · {detail} · {badge}", port = port.as_str());
                let response = ui
                    .push_id(("vlan-marker", port), |ui| {
                        ui.put(
                            bounds,
                            egui::Button::new(egui::RichText::new(badge).color(Color32::WHITE))
                                .fill(Color32::from_rgb(39, 67, 95)),
                        )
                    })
                    .inner;
                response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                if response.on_hover_text(label).clicked() {
                    selected = Some(device.id.clone());
                }
            }
        }
        selected
    }
}

fn field(ui: &mut egui::Ui, name: &str, value: &mut String, max: usize) {
    let label = ui.label(name);
    ui.add(
        egui::TextEdit::singleline(value)
            .desired_width(ui.available_width())
            .char_limit(max),
    )
    .labelled_by(label.id);
}
