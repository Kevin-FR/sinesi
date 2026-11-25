//! Durable settings for VLAN and the single spanning tree. Runtime tables
//! and timers are owned by the simulated network.
use super::{DeviceKind, Diagnostic, Id, Medium, Project};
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
}

impl SwitchingConfig {
    pub fn is_empty(&self) -> bool {
        self.ports.is_empty() && self.stp.is_none()
    }

    pub fn uses_vlan(&self) -> bool {
        self.ports.values().any(|port| !port.vlan.is_default())
    }

    pub fn port(&self, id: &Id) -> Option<&SwitchPortConfig> {
        self.ports.get(id)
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
                        project
                            .device_for_interface(other)
                            .is_some_and(|endpoint| endpoint.kind == DeviceKind::Modem)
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
