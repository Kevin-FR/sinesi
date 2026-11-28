//! Portable routing configuration. No operating-system routing table is consulted.
use crate::*;
use std::net::Ipv4Addr;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StaticRoute {
    pub network: Ipv4Addr,
    pub prefix: u8,
    pub gateway: Option<Ipv4Addr>,
    pub interface: Id,
}
impl StaticRoute {
    pub fn validate(&self, device: &Device) -> Result<(), Diagnostic> {
        let bad = || Diagnostic::new("routing.invalid_route", self.interface.as_str());
        let mask = if self.prefix == 0 {
            0
        } else {
            u32::MAX
                .checked_shl(u32::from(32_u8.saturating_sub(self.prefix)))
                .ok_or_else(bad)?
        };
        if self.prefix > 32 || u32::from(self.network) & !mask != 0 || self.network.is_multicast() {
            return Err(bad());
        }
        let nic = device
            .interfaces
            .iter()
            .find(|i| i.id == self.interface)
            .ok_or_else(bad)?;
        let Some(Ipv4Config::Static {
            address,
            prefix_length,
        }) = &nic.ipv4
        else {
            return Err(bad());
        };
        if *prefix_length > 32 {
            return Err(bad());
        }
        let address: Ipv4Addr = address.parse().map_err(|_| bad())?;
        if let Some(gateway) = self.gateway {
            let mask = if *prefix_length == 0 {
                0
            } else {
                u32::MAX << (32 - prefix_length)
            };
            if gateway.is_unspecified()
                || gateway.is_multicast()
                || gateway.is_loopback()
                || gateway == address
                || u32::from(gateway) & mask != u32::from(address) & mask
                || (*prefix_length < 31
                    && (u32::from(gateway) & !mask == 0 || u32::from(gateway) & !mask == !mask))
            {
                return Err(bad());
            }
        }
        Ok(())
    }
}
pub const MAX_LINK_STATE_ROUTERS: usize = 32;

/// An empty cost table enables all static IPv4 Ethernet interfaces at cost 1.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkStateConfig {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub interface_costs: BTreeMap<Id, u8>,
}

impl LinkStateConfig {
    pub fn validate(&self, device: &Device) -> Result<(), Diagnostic> {
        let eligible = |nic: &Interface| {
            nic.medium == Medium::Ethernet && matches!(nic.ipv4, Some(Ipv4Config::Static { .. }))
        };
        if device.kind != DeviceKind::Router
            || device.network.forwarding == Some(false)
            || !device.interfaces.iter().any(eligible)
            || self.interface_costs.iter().any(|(id, cost)| {
                !(1..=100).contains(cost)
                    || !device
                        .interfaces
                        .iter()
                        .any(|nic| &nic.id == id && eligible(nic))
            })
        {
            return Err(Diagnostic::new(
                "link_state.invalid_config",
                device.id.as_str(),
            ));
        }
        Ok(())
    }

    pub fn interface_cost(&self, id: &Id) -> u8 {
        self.interface_costs.get(id).copied().unwrap_or(1)
    }
}
