use super::*;
use std::net::Ipv4Addr;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArpPolicy {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inspect: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub detect_conflicts: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monitor_port: Option<Id>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bindings: Vec<ArpBinding>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArpBinding {
    pub interface: Id,
    pub address: Ipv4Addr,
    pub mac: String,
}

impl ArpPolicy {
    pub fn is_empty(&self) -> bool {
        !self.inspect
            && !self.detect_conflicts
            && self.monitor_port.is_none()
            && self.bindings.is_empty()
    }

    pub fn validate(&self, device: &Device) -> Result<(), Diagnostic> {
        let switch = device.kind == DeviceKind::Switch;
        let belongs = |port: &Id| device.interfaces.iter().any(|nic| &nic.id == port);
        let error = || Diagnostic::new("arp.protection.invalid_policy", device.id.as_str());
        if self.bindings.len() > 128
            || self.inspect && !switch
            || self
                .monitor_port
                .as_ref()
                .is_some_and(|port| !switch || !belongs(port))
            || self.detect_conflicts && switch
        {
            return Err(error());
        }
        let mut pairs = BTreeSet::new();
        for binding in &self.bindings {
            let mut parts = binding.mac.split(':');
            let first = parts.next().unwrap_or_default();
            if first.len() != 2
                || !u8::from_str_radix(first, 16).is_ok_and(|value| value & 1 == 0)
                || parts.clone().count() != 5
                || parts.any(|part| part.len() != 2 || u8::from_str_radix(part, 16).is_err())
                || !belongs(&binding.interface)
                || binding.address.is_unspecified()
                || binding.address.is_multicast()
                || binding.address.is_broadcast()
                || !pairs.insert((&binding.interface, binding.address))
            {
                return Err(error());
            }
        }
        Ok(())
    }

    pub fn binding(&self, port: &Id, address: Ipv4Addr) -> Option<&ArpBinding> {
        self.bindings
            .iter()
            .find(|b| &b.interface == port && b.address == address)
    }
}
