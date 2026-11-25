//! Durable IPv6 configuration. Neighbor state belongs to the simulation.
use super::{Diagnostic, Interface};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, net::Ipv6Addr};

pub const J9_PROJECT_VERSION: u32 = 10;
pub const J9_PROJECT_PROFILE: &str = "sns-educational-advanced-v1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ipv6Config {
    pub addresses: Vec<Ipv6StaticAddress>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ipv6StaticAddress {
    pub address: Ipv6Addr,
    #[serde(default = "default_prefix_length")]
    pub prefix_length: u8,
}

const fn default_prefix_length() -> u8 {
    64
}

impl Ipv6Config {
    pub(super) fn validate(
        &self,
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
            if address.is_unspecified()
                || address.is_loopback()
                || address.is_multicast()
                || address.is_unicast_link_local()
            {
                return Err(Diagnostic::new("validation.reserved_ipv6", target));
            }
            if !addresses.insert(address) {
                return Err(Diagnostic::new("validation.duplicate_ipv6", target));
            }
        }
        Ok(())
    }
}

impl Interface {
    /// The link-local address exists only on interfaces with IPv6 enabled.
    pub fn ipv6_link_local(&self) -> Option<Ipv6Addr> {
        self.ipv6.as_ref()?;
        let mac: Vec<u8> = self
            .mac
            .split(':')
            .map(|part| u8::from_str_radix(part, 16))
            .collect::<Result<_, _>>()
            .ok()?;
        let [first, second, third, fourth, fifth, sixth]: [u8; 6] = mac.try_into().ok()?;
        Some(Ipv6Addr::new(
            0xfe80,
            0,
            0,
            0,
            u16::from_be_bytes([first ^ 2, second]),
            u16::from_be_bytes([third, 0xff]),
            u16::from_be_bytes([0xfe, fourth]),
            u16::from_be_bytes([fifth, sixth]),
        ))
    }
}
