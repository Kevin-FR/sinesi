use sns_i18n::Language;
use sns_model::{Device, Id, Interface, Ipv6Config, Ipv6Gateway, Ipv6Route, Ipv6StaticAddress};
use std::{collections::BTreeMap, net::Ipv6Addr};

#[derive(Default)]
pub(super) struct Inputs {
    interfaces: BTreeMap<Id, InterfaceInputs>,
    routes: BTreeMap<Id, String>,
}

impl Inputs {
    pub(super) fn clear(&mut self) {
        self.interfaces.clear();
        self.routes.clear();
    }

    pub(super) fn contains_key(&self, id: &Id) -> bool {
        self.interfaces.contains_key(id)
    }
}

struct InterfaceInputs {
    addresses: String,
    link_local: String,
    advertise_prefix: String,
    gateway: String,
}

fn address_list(input: &str) -> Result<Vec<Ipv6StaticAddress>, &'static str> {
    let mut addresses = Vec::with_capacity(4);
    for line in input.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if addresses.len() == 4 {
            return Err("ipv6.address_limit");
        }
        let (address, prefix) = line.split_once('/').unwrap_or((line, "64"));
        let address = address.parse().map_err(|_| "validation.invalid_ipv6")?;
        let prefix_length = prefix
            .parse::<u8>()
            .ok()
            .filter(|value| (1..=128).contains(value))
            .ok_or("validation.invalid_ipv6_prefix")?;
        addresses.push(Ipv6StaticAddress {
            address,
            prefix_length,
        });
    }
    Ok(addresses)
}

pub(super) fn edit_interface(
    ui: &mut egui::Ui,
    language: Language,
    nic: &mut Interface,
    inputs: &mut Inputs,
    router: bool,
    expert: bool,
    gateway: &mut Option<Ipv6Gateway>,
) -> bool {
    let mut enabled = nic.ipv6.is_some();
    if ui
        .checkbox(&mut enabled, language.text("ipv6.enable"))
        .changed()
    {
        if enabled {
            nic.ipv6 = Some(Ipv6Config::default());
        } else {
            nic.ipv6 = None;
            if gateway
                .as_ref()
                .is_some_and(|gateway| gateway.interface == nic.id)
            {
                *gateway = None;
            }
        }
    }
    let Some(config) = nic.ipv6.as_mut() else {
        return true;
    };
    let input = inputs
        .interfaces
        .entry(nic.id.clone())
        .or_insert_with(|| InterfaceInputs {
            addresses: config
                .addresses
                .iter()
                .map(|entry| format!("{}/{}", entry.address, entry.prefix_length))
                .collect::<Vec<_>>()
                .join("\n"),
            link_local: config
                .link_local
                .map(|address| address.to_string())
                .unwrap_or_default(),
            advertise_prefix: config
                .advertise_prefix
                .map(|address| address.to_string())
                .unwrap_or_default(),
            gateway: gateway
                .as_ref()
                .filter(|gateway| gateway.interface == nic.id)
                .map(|gateway| gateway.address.to_string())
                .unwrap_or_default(),
        });
    let label = ui.label(language.text("ipv6.configured_addresses"));
    ui.add(
        egui::TextEdit::multiline(&mut input.addresses)
            .id_salt(("static-ipv6", &nic.id))
            .font(egui::TextStyle::Monospace)
            .desired_rows(2)
            .char_limit(200),
    )
    .labelled_by(label.id);
    match address_list(&input.addresses) {
        Ok(addresses) => config.addresses = addresses,
        Err(code) => {
            ui.colored_label(egui::Color32::LIGHT_RED, language.text(code));
            return false;
        }
    }
    let mut valid = true;
    if expert {
        egui::CollapsingHeader::new(language.text("ipv6.advanced"))
            .id_salt(("ipv6-routed-interface", &nic.id))
            .show(ui, |ui| {
                address_field(
                    ui,
                    language,
                    "ipv6.link_local_manual",
                    &mut input.link_local,
                );
                if router {
                    address_field(
                        ui,
                        language,
                        "ipv6.advertise_prefix",
                        &mut input.advertise_prefix,
                    );
                } else {
                    ui.checkbox(&mut config.slaac, language.text("ipv6.slaac"));
                    address_field(ui, language, "ipv6.gateway", &mut input.gateway);
                }
            });
        let mut read = |ui: &mut egui::Ui, key, text: &str| match parse_optional_address(text) {
            Ok(address) => Some(address),
            Err(()) => {
                ui.colored_label(egui::Color32::LIGHT_RED, language.text(key));
                valid = false;
                None
            }
        };
        if let Some(address) = read(ui, "ipv6.invalid_link_local", &input.link_local) {
            config.link_local = address;
        }
        if router {
            if let Some(address) = read(ui, "ipv6.invalid_advertisement", &input.advertise_prefix) {
                config.advertise_prefix = address;
            }
        } else if let Some(address) = read(ui, "ipv6.invalid_route", &input.gateway) {
            if let Some(address) = address {
                *gateway = Some(Ipv6Gateway {
                    address,
                    interface: nic.id.clone(),
                });
            } else if gateway
                .as_ref()
                .is_some_and(|gateway| gateway.interface == nic.id)
            {
                *gateway = None;
            }
        }
    }
    show_link_local(ui, language, nic);
    valid
}

fn parse_optional_address(text: &str) -> Result<Option<Ipv6Addr>, ()> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse().map(Some).map_err(|_| ())
}

fn address_field(ui: &mut egui::Ui, language: Language, key: &str, text: &mut String) {
    let label = ui.label(language.text(key));
    ui.add(egui::TextEdit::singleline(text).char_limit(45))
        .labelled_by(label.id);
}

fn parse_route(line: &str) -> Result<Ipv6Route, ()> {
    let parts = line.split_whitespace().collect::<Vec<_>>();
    let [network, gateway, interface] = parts.as_slice() else {
        return Err(());
    };
    let (network, prefix) = network.split_once('/').ok_or(())?;
    Ok(Ipv6Route {
        network: network.parse().map_err(|_| ())?,
        prefix: prefix.parse().map_err(|_| ())?,
        gateway: if *gateway == "-" {
            None
        } else {
            parse_optional_address(gateway)?
        },
        interface: Id::new(*interface).map_err(|_| ())?,
    })
}

fn route_text(route: &Ipv6Route) -> String {
    format!(
        "{}/{} {} {}",
        route.network,
        route.prefix,
        route
            .gateway
            .map(|ip| ip.to_string())
            .unwrap_or_else(|| "-".into()),
        route.interface.as_str()
    )
}

pub(super) fn edit_router(
    ui: &mut egui::Ui,
    language: Language,
    device: &mut Device,
    inputs: &mut Inputs,
) -> bool {
    ui.checkbox(
        &mut device.network.ipv6_forwarding,
        language.text("ipv6.forwarding"),
    );
    let text = inputs.routes.entry(device.id.clone()).or_insert_with(|| {
        device
            .network
            .ipv6_routes
            .iter()
            .map(route_text)
            .collect::<Vec<_>>()
            .join("\n")
    });
    let label = ui.label(language.text("ipv6.static_routes"));
    ui.label(language.text("ipv6.routes_syntax"));
    ui.add(
        egui::TextEdit::multiline(text)
            .id_salt(("ipv6-routes", &device.id))
            .font(egui::TextStyle::Monospace)
            .desired_rows(3)
            .char_limit(60_000),
    )
    .labelled_by(label.id);
    match text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(parse_route)
        .collect()
    {
        Ok(routes) => {
            device.network.ipv6_routes = routes;
            true
        }
        Err(()) => {
            ui.colored_label(
                egui::Color32::LIGHT_RED,
                language.text("ipv6.invalid_route"),
            );
            false
        }
    }
}

pub(super) fn show_routes(ui: &mut egui::Ui, language: Language, routes: &[Ipv6Route]) {
    if !routes.is_empty() {
        ui.label(language.text("ipv6.static_routes"));
        for route in routes {
            ui.monospace(route_text(route));
        }
    }
}

fn show_link_local(ui: &mut egui::Ui, language: Language, nic: &Interface) {
    if let Some(address) = nic.ipv6_link_local() {
        ui.label(language.text("ipv6.link_local"));
        ui.add(egui::Label::new(egui::RichText::new(format!("{address}/64")).monospace()).wrap());
    }
}

pub(super) fn show_interface(ui: &mut egui::Ui, language: Language, nic: &Interface) {
    if let Some(config) = &nic.ipv6 {
        if !config.addresses.is_empty() {
            ui.label(language.text("ipv6.configured"));
        }
        for entry in &config.addresses {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("{}/{}", entry.address, entry.prefix_length))
                        .monospace(),
                )
                .wrap(),
            );
        }
        show_link_local(ui, language, nic);
    }
}

pub(super) fn show_learned(
    ui: &mut egui::Ui,
    language: Language,
    view: &sns_protocols::Ipv6InterfaceView,
) {
    for address in &view.autoconfigured {
        ui.label(language.text("ipv6.learned_address"));
        ui.monospace(format!("{address}/64"));
    }
    if let Some(gateway) = view.default_router {
        ui.label(language.text("ipv6.learned_gateway"));
        ui.monospace(gateway.to_string());
    }
}

pub(super) fn show_cache(
    ui: &mut egui::Ui,
    language: Language,
    neighbors: &BTreeMap<(Id, Ipv6Addr), sns_protocols::Neighbor>,
) {
    ui.heading(language.text("ipv6.neighbor_cache"));
    if neighbors.is_empty() {
        ui.label(language.text("ipv6.neighbor_empty"));
    }
    for ((interface, address), neighbor) in neighbors {
        ui.label(
            language
                .format(
                    "ipv6.neighbor_row",
                    &[
                        ("interface", interface.as_str()),
                        ("address", &address.to_string()),
                        ("mac", &neighbor.mac),
                        ("expires", &neighbor.expires_us.0.to_string()),
                    ],
                )
                .unwrap(),
        );
    }
}
