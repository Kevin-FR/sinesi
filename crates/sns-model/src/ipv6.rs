//! Durable IPv6 configuration. Neighbor state belongs to the simulation.
use super::{Device, DeviceKind, Diagnostic, Id, Interface};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, net::Ipv6Addr};

pub const J9_PROJECT_VERSION: u32 = 10;
pub const J9_PROJECT_PROFILE: &str = "sns-educational-advanced-v1";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ipv6Config {
    pub addresses: Vec<Ipv6StaticAddress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_local: Option<Ipv6Addr>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub slaac: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advertise_prefix: Option<Ipv6Addr>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ipv6StaticAddress {
    pub address: Ipv6Addr,
    #[serde(default = "default_prefix_length")]
    pub prefix_length: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ipv6Gateway {
    pub address: Ipv6Addr,
    pub interface: Id,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ipv6Route {
    pub network: Ipv6Addr,
    pub prefix: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gateway: Option<Ipv6Addr>,
    pub interface: Id,
}

pub fn ipv6_prefix(address: Ipv6Addr, length: u8) -> Ipv6Addr {
    Ipv6Addr::from(u128::from(address) & !(u128::MAX.checked_shr(u32::from(length)).unwrap_or(0)))
}

fn global_unicast(address: Ipv6Addr) -> bool {
    !address.is_unspecified()
        && !address.is_loopback()
        && !address.is_multicast()
        && !address.is_unicast_link_local()
}

impl Device {
    pub fn has_ipv6_routing_configuration(&self) -> bool {
        self.network.ipv6_forwarding
            || self.network.ipv6_gateway.is_some()
            || !self.network.ipv6_routes.is_empty()
    }

    pub fn ipv6_capable(&self) -> bool {
        matches!(
            self.kind,
            DeviceKind::Workstation | DeviceKind::Notebook | DeviceKind::Router
        )
    }

    pub(super) fn validate_ipv6_routing(&self) -> Result<(), Diagnostic> {
        let bad = || Diagnostic::new("ipv6.invalid_route", self.id.as_str());
        let ipv6_interface = |id: &Id| {
            self.interfaces
                .iter()
                .find(|nic| &nic.id == id && nic.ipv6.is_some())
        };
        if self.network.ipv6_forwarding
            && (self.kind != DeviceKind::Router
                || self.network.firewall.is_some()
                || self
                    .interfaces
                    .iter()
                    .filter(|nic| nic.ipv6.is_some())
                    .count()
                    < 2)
        {
            return Err(bad());
        }
        if let Some(gateway) = &self.network.ipv6_gateway
            && (self.kind == DeviceKind::Router
                || !gateway.address.is_unicast_link_local()
                || ipv6_interface(&gateway.interface)
                    .is_none_or(|nic| nic.ipv6_link_local() == Some(gateway.address)))
        {
            return Err(bad());
        }
        if self.network.ipv6_routes.len() > 256 {
            return Err(Diagnostic::new("resource.limit_exceeded", self.id.as_str()));
        }
        let mut routes = BTreeSet::new();
        for route in &self.network.ipv6_routes {
            if self.kind != DeviceKind::Router
                || route.prefix > 128
                || ipv6_prefix(route.network, route.prefix) != route.network
                || route.network.is_multicast()
                || route.network.is_loopback()
                || route.network.is_unicast_link_local()
                || !routes.insert((route.network, route.prefix, route.interface.clone()))
            {
                return Err(bad());
            }
            let nic = ipv6_interface(&route.interface).ok_or_else(bad)?;
            if let Some(gateway) = route.gateway {
                let addresses = &nic.ipv6.as_ref().unwrap().addresses;
                let reachable = if gateway.is_unicast_link_local() {
                    nic.ipv6_link_local() != Some(gateway)
                } else {
                    global_unicast(gateway)
                        && !addresses.iter().any(|entry| entry.address == gateway)
                        && addresses.iter().any(|entry| {
                            ipv6_prefix(entry.address, entry.prefix_length)
                                == ipv6_prefix(gateway, entry.prefix_length)
                        })
                };
                if !reachable {
                    return Err(bad());
                }
            }
        }
        Ok(())
    }
}

const fn default_prefix_length() -> u8 {
    64
}

impl Ipv6Config {
    pub fn uses_extended_profile(&self) -> bool {
        self.link_local.is_some() || self.slaac || self.advertise_prefix.is_some()
    }

    pub(super) fn validate(
        &self,
        device: &Device,
        interface: &Interface,
        addresses: &mut BTreeSet<Ipv6Addr>,
    ) -> Result<(), Diagnostic> {
        let target = interface.id.as_str();
        if self.addresses.len() > 4 {
            return Err(Diagnostic::new("resource.limit_exceeded", target));
        }
        for entry in &self.addresses {
            let address = entry.address;
            if !(1..=128).contains(&entry.prefix_length) {
                return Err(Diagnostic::new("validation.invalid_ipv6_prefix", target));
            }
            if !global_unicast(address) {
                return Err(Diagnostic::new("validation.reserved_ipv6", target));
            }
            if !addresses.insert(address) {
                return Err(Diagnostic::new("validation.duplicate_ipv6", target));
            }
        }
        if self.link_local.is_some_and(|address| {
            !address.is_unicast_link_local()
                || ipv6_prefix(address, 64) != Ipv6Addr::from(0xfe80_u128 << 112)
        }) {
            return Err(Diagnostic::new("ipv6.invalid_link_local", target));
        }
        if self.slaac && device.kind == DeviceKind::Router {
            return Err(Diagnostic::new("ipv6.invalid_advertisement", target));
        }
        if let Some(prefix) = self.advertise_prefix
            && (device.kind != DeviceKind::Router
                || !device.network.ipv6_forwarding
                || !global_unicast(prefix)
                || ipv6_prefix(prefix, 64) != prefix
                || !self.addresses.iter().any(|entry| {
                    entry.prefix_length == 64 && ipv6_prefix(entry.address, 64) == prefix
                }))
        {
            return Err(Diagnostic::new("ipv6.invalid_advertisement", target));
        }
        Ok(())
    }
}

impl Interface {
    /// The link-local address exists only on interfaces with IPv6 enabled.
    pub fn ipv6_link_local(&self) -> Option<Ipv6Addr> {
        self.ipv6
            .as_ref()?
            .link_local
            .or_else(|| self.ipv6_eui64_address(Ipv6Addr::from(0xfe80_u128 << 112)))
    }

    pub fn ipv6_eui64_address(&self, prefix: Ipv6Addr) -> Option<Ipv6Addr> {
        let mac: Vec<u8> = self
            .mac
            .split(':')
            .map(|part| u8::from_str_radix(part, 16))
            .collect::<Result<_, _>>()
            .ok()?;
        let [first, second, third, fourth, fifth, sixth]: [u8; 6] = mac.try_into().ok()?;
        let interface =
            u64::from_be_bytes([first ^ 2, second, third, 0xff, 0xfe, fourth, fifth, sixth]);
        Some(Ipv6Addr::from(
            u128::from(ipv6_prefix(prefix, 64)) | u128::from(interface),
        ))
    }
}
