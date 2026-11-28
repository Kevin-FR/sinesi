use super::*;

fn parse_bindings(text: &str) -> Option<Vec<ArpBinding>> {
    let mut entries = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let mut parts = line.split_whitespace();
        let interface = Id::new(parts.next()?).ok()?;
        let address = parts.next()?.parse().ok()?;
        let mac = parts.next()?.to_ascii_lowercase();
        if parts.next().is_some() || entries.len() == 128 {
            return None;
        }
        entries.push(ArpBinding {
            interface,
            address,
            mac,
        });
    }
    Some(entries)
}

pub(super) fn configure(
    ui: &mut egui::Ui,
    language: Language,
    device: &mut Device,
    state: egui::Id,
) -> bool {
    if device.interfaces.is_empty() || device.kind == DeviceKind::Modem {
        return true;
    }
    let switch = device.kind == DeviceKind::Switch;
    let mut policy = device
        .network
        .arp_policy
        .as_deref()
        .cloned()
        .unwrap_or_default();
    let open = egui::CollapsingHeader::new(language.text("arp_protection"))
        .id_salt("arp-protection")
        .show(ui, |ui| {
            if switch {
                ui.checkbox(&mut policy.inspect, language.text("arp_inspect"));
                ui.horizontal(|ui| {
                    let label = ui.label(language.text("arp_observer"));
                    egui::ComboBox::from_id_salt("arp-observer")
                        .selected_text(policy.monitor_port.as_ref().map(Id::as_str).unwrap_or("—"))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut policy.monitor_port, None, "—");
                            for nic in &device.interfaces {
                                ui.selectable_value(
                                    &mut policy.monitor_port,
                                    Some(nic.id.clone()),
                                    nic.id.as_str(),
                                );
                            }
                        })
                        .response
                        .labelled_by(label.id);
                });
            } else {
                ui.checkbox(
                    &mut policy.detect_conflicts,
                    language.text("arp_detect_conflicts"),
                );
            }
            let mut text = ui
                .data_mut(|data| data.get_temp::<String>(state))
                .unwrap_or_else(|| {
                    policy
                        .bindings
                        .iter()
                        .map(|b| format!("{} {} {}", b.interface.as_str(), b.address, b.mac))
                        .collect::<Vec<_>>()
                        .join("\n")
                });
            let label = ui.label(language.text("arp_binding_fields"));
            ui.add(
                egui::TextEdit::multiline(&mut text)
                    .id_salt("arp-bindings")
                    .desired_rows(2)
                    .char_limit(8192),
            )
            .labelled_by(label.id);
            ui.data_mut(|data| data.insert_temp(state, text.clone()));
            parse_bindings(&text)
        });
    let Some(result) = open.body_returned else {
        return true;
    };
    let Some(bindings) = result else {
        ui.colored_label(
            Color32::LIGHT_RED,
            language.text("arp.protection.invalid_policy"),
        );
        return false;
    };
    policy.bindings = bindings;
    if policy.validate(device).is_err() {
        ui.colored_label(
            Color32::LIGHT_RED,
            language.text("arp.protection.invalid_policy"),
        );
        return false;
    }
    device.network.arp_policy = (!policy.is_empty()).then(|| Box::new(policy));
    true
}

pub(super) fn show_alerts(
    ui: &mut egui::Ui,
    language: Language,
    device: &Id,
    trace: &[sns_engine::TraceEvent],
) {
    for event in trace
        .iter()
        .rev()
        .filter(|event| {
            &event.device_id == device
                && matches!(
                    event.kind.as_str(),
                    "arp.protection.conflict" | "arp.protection.dropped"
                )
        })
        .take(4)
    {
        let address = event
            .payload
            .get("address")
            .and_then(|value| value.as_str())
            .unwrap_or("—");
        let label = if event.kind == "arp.protection.conflict" {
            language.text("arp_conflict_alert")
        } else {
            language.text("arp_rejected_alert")
        };
        ui.colored_label(Color32::LIGHT_RED, format!("{label} · {address}"));
    }
}
