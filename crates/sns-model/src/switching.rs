//! Durable settings for VLAN and the single spanning tree. Runtime tables
//! and timers are owned by the simulated network.
use super::{DeviceKind, Diagnostic, Id, Ipv4Config, J9_EXTENDED_PROJECT_VERSION, Medium, Project};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwitchingConfig {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ports: BTreeMap<Id, SwitchPortConfig>,
    /// A missing tree preserves the historical loop guard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stp: Option<SpanningTreeConfig>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub loop_demo: bool,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub tagged_modems: BTreeSet<Id>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub router_subinterfaces: BTreeMap<Id, RouterSubinterface>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouterSubinterface {
    pub parent: Id,
    pub vid: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwitchPortConfig {
    #[serde(default, skip_serializing_if = "VlanPort::is_default")]
    pub vlan: VlanPort,
    #[serde(
        default = "default_port_cost",
        skip_serializing_if = "is_default_port_cost"
    )]
    pub cost: u16,
}
impl Default for SwitchPortConfig {
    fn default() -> Self {
        Self {
            vlan: VlanPort::default(),
            cost: default_port_cost(),
        }
    }
}

const fn default_port_cost() -> u16 {
    19
}
fn is_default_port_cost(cost: &u16) -> bool {
    *cost == default_port_cost()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum VlanPort {
    Access {
        vid: u16,
    },
    Trunk {
        allowed: Vec<u16>,
        #[serde(default = "default_vid")]
        native: u16,
    },
}
const fn default_vid() -> u16 {
    1
}
impl Default for VlanPort {
    fn default() -> Self {
        Self::Access { vid: default_vid() }
    }
}
impl VlanPort {
    fn is_default(&self) -> bool {
        self == &Self::default()
    }

    fn valid(&self) -> bool {
        let valid_vid = |vid: &u16| (1..=4094).contains(vid);
        match self {
            Self::Access { vid } => valid_vid(vid),
            Self::Trunk { allowed, native } => {
                allowed.len() <= 128
                    && allowed.contains(native)
                    && allowed.iter().all(valid_vid)
                    && allowed.iter().collect::<BTreeSet<_>>().len() == allowed.len()
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpanningTreeConfig {
    #[serde(default, skip_serializing_if = "StpTimers::is_default")]
    pub timers: StpTimers,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub priorities: BTreeMap<Id, u16>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rapid: bool,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub edge_ports: BTreeSet<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StpTimers {
    pub hello_s: u8,
    pub max_age_s: u8,
    pub forward_delay_s: u8,
}

impl Default for StpTimers {
    fn default() -> Self {
        Self {
            hello_s: 2,
            max_age_s: 20,
            forward_delay_s: 15,
        }
    }
}
impl StpTimers {
    pub const RAPID: Self = Self {
        hello_s: 1,
        max_age_s: 6,
        forward_delay_s: 4,
    };

    fn is_default(&self) -> bool {
        self == &Self::default()
    }

    fn valid(self) -> bool {
        let Self {
            hello_s,
            max_age_s,
            forward_delay_s,
        } = self;
        (1..=10).contains(&hello_s)
            && (6..=40).contains(&max_age_s)
            && (4..=30).contains(&forward_delay_s)
            && max_age_s >= 2 * (hello_s + 1)
            && max_age_s <= 2 * (forward_delay_s - 1)
    }
}
impl SpanningTreeConfig {
    pub fn priority(&self, switch: &Id) -> u16 {
        self.priorities.get(switch).copied().unwrap_or(32768)
    }

    pub fn edge_eligible(project: &Project, port: &Id) -> bool {
        project.device_for_interface(port).is_some_and(|device| {
            device.kind == DeviceKind::Switch
                && device
                    .interfaces
                    .iter()
                    .any(|nic| &nic.id == port && nic.medium == Medium::Ethernet)
        }) && !project
            .links
            .iter()
            .filter(|link| link.endpoints.contains(port))
            .flat_map(|link| link.endpoints.iter().filter(|peer| *peer != port))
            .any(|peer| {
                project.device_for_interface(peer).is_some_and(|device| {
                    matches!(device.kind, DeviceKind::Switch | DeviceKind::Modem)
                })
            })
    }
}

impl SwitchingConfig {
    pub fn is_empty(&self) -> bool {
        self.ports.is_empty() && self.stp.is_none() && !self.uses_extended_profile()
    }

    pub fn uses_extended_profile(&self) -> bool {
        self.loop_demo
            || !self.tagged_modems.is_empty()
            || !self.router_subinterfaces.is_empty()
            || self
                .stp
                .as_ref()
                .is_some_and(|stp| stp.rapid || !stp.edge_ports.is_empty())
    }

    pub fn uses_vlan(&self) -> bool {
        !self.router_subinterfaces.is_empty()
            || !self.tagged_modems.is_empty()
            || self.ports.values().any(|port| !port.vlan.is_default())
    }

    pub fn port(&self, id: &Id) -> Option<&SwitchPortConfig> {
        self.ports.get(id)
    }

    pub fn modem_version(project: &Project, device: &Id) -> u8 {
        if project
            .switching
            .as_ref()
            .is_some_and(|config| config.tagged_modems.contains(device))
        {
            2
        } else {
            1
        }
    }

    pub fn native_mismatch<'a>(
        &self,
        project: &'a Project,
        port: &Id,
    ) -> Option<(&'a Id, u16, u16)> {
        let VlanPort::Trunk { native, .. } = &self.port(port)?.vlan else {
            return None;
        };
        let link = project
            .links
            .iter()
            .find(|link| link.endpoints.contains(port))?;
        let peer = link.endpoints.iter().find(|endpoint| *endpoint != port)?;
        let VlanPort::Trunk {
            native: peer_native,
            ..
        } = &self.port(peer)?.vlan
        else {
            return None;
        };
        (*native != *peer_native).then_some((peer, *native, *peer_native))
    }

    pub(super) fn validate(&self, project: &Project) -> Result<(), Diagnostic> {
        if self.uses_extended_profile() && project.schema_version < J9_EXTENDED_PROJECT_VERSION {
            return Err(Diagnostic::new("project.unsupported_version", "switching"));
        }
        if self.loop_demo
            && (self.stp.is_some()
                || !project.wireless_links().is_empty()
                || project.devices.iter().any(|d| d.kind == DeviceKind::Modem))
        {
            return Err(Diagnostic::new("switch.demo_incompatible", "switching"));
        }
        for modem in &self.tagged_modems {
            if project
                .device(modem)
                .is_none_or(|d| d.kind != DeviceKind::Modem)
            {
                return Err(Diagnostic::new("project.invalid_reference", modem.as_str()));
            }
        }
        let mut memberships = BTreeSet::new();
        for (id, subinterface) in &self.router_subinterfaces {
            let valid = project.device_for_interface(id).is_some_and(|owner| {
                owner.kind == DeviceKind::Router
                    && owner.interfaces.iter().any(|nic| {
                        &nic.id == id
                            && nic.medium == Medium::Ethernet
                            && matches!(nic.ipv4, Some(Ipv4Config::Static { .. }))
                            && nic.ipv6.is_none()
                    })
                    && owner
                        .interfaces
                        .iter()
                        .any(|nic| nic.id == subinterface.parent && nic.medium == Medium::Ethernet)
            }) && (1..=4094).contains(&subinterface.vid)
                && !self.router_subinterfaces.contains_key(&subinterface.parent)
                && !project.links.iter().any(|link| link.endpoints.contains(id))
                && memberships.insert((&subinterface.parent, subinterface.vid));
            if !valid {
                return Err(Diagnostic::new("validation.invalid_vlan", id.as_str()));
            }
        }
        for (port, config) in &self.ports {
            let device = project
                .device_for_interface(port)
                .filter(|owner| owner.kind == DeviceKind::Switch)
                .ok_or_else(|| Diagnostic::new("project.invalid_reference", port.as_str()))?;
            let nic = device
                .interfaces
                .iter()
                .find(|nic| &nic.id == port)
                .unwrap();
            let trunk_to_modem = matches!(config.vlan, VlanPort::Trunk { .. })
                && project
                    .links
                    .iter()
                    .filter(|link| link.endpoints.contains(port))
                    .flat_map(|link| &link.endpoints)
                    .any(|other| {
                        project.device_for_interface(other).is_some_and(|endpoint| {
                            endpoint.kind == DeviceKind::Modem
                                && !self.tagged_modems.contains(&endpoint.id)
                        })
                    });
            if !config.vlan.valid() || nic.medium != Medium::Ethernet || trunk_to_modem {
                return Err(Diagnostic::new("validation.invalid_vlan", port.as_str()));
            }
            if config.cost == 0 {
                return Err(Diagnostic::new(
                    "validation.invalid_stp_cost",
                    port.as_str(),
                ));
            }
        }
        if let Some(stp) = &self.stp {
            if !stp.timers.valid() {
                return Err(Diagnostic::new(
                    "validation.invalid_stp_timers",
                    "switching",
                ));
            }
            for port in &stp.edge_ports {
                if !stp.rapid || !SpanningTreeConfig::edge_eligible(project, port) {
                    return Err(Diagnostic::new(
                        "validation.invalid_stp_edge",
                        port.as_str(),
                    ));
                }
            }
            for (device, priority) in &stp.priorities {
                if project
                    .device(device)
                    .is_none_or(|device| device.kind != DeviceKind::Switch)
                {
                    return Err(Diagnostic::new(
                        "project.invalid_reference",
                        device.as_str(),
                    ));
                }
                if !priority.is_multiple_of(4096) {
                    return Err(Diagnostic::new(
                        "validation.invalid_stp_priority",
                        device.as_str(),
                    ));
                }
            }
        }
        Ok(())
    }
}
