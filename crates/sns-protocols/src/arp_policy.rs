//! Local ARP protections and metadata-only observation of switched frames.
use super::*;

impl Network {
    pub(super) fn inspect_arp_frame(
        &self,
        c: &mut Context<'_>,
        device: &Device,
        port: &Id,
        frame: &Frame,
    ) -> bool {
        let Some(policy) = &device.network.arp_policy else {
            return true;
        };
        if let Some(observer) = &policy.monitor_port
            && observer != port
        {
            c.fact(
                "arp.protection.observed",
                &device.id,
                json!({
                    "interface":port, "observer":observer, "frame_id":frame.frame_id,
                    "ether_type":frame.ether_type, "vlan":frame.vlan,
                    "source_mac":frame.source_mac, "destination_mac":frame.destination_mac,
                }),
            );
        }
        let Payload::Arp {
            sender_ip,
            sender_mac,
            operation,
            ..
        } = &frame.payload
        else {
            return true;
        };
        if !policy.inspect {
            return true;
        }
        let rule = if !sender_mac.eq_ignore_ascii_case(&frame.source_mac) {
            "ethernet_source"
        } else if *operation == 1 && sender_ip.is_unspecified() {
            return true;
        } else if let Some(binding) = policy.binding(port, *sender_ip) {
            if binding.mac.eq_ignore_ascii_case(sender_mac) {
                return true;
            }
            "declared_binding"
        } else if self.dhcp_matches_peer(c, port, *sender_ip, sender_mac) {
            return true;
        } else {
            "no_binding"
        };
        c.fact("arp.protection.dropped", &device.id, json!({
            "interface":port, "address":sender_ip, "mac":sender_mac, "rule":rule, "frame_id":frame.frame_id,
        }));
        false
    }

    fn dhcp_matches_peer(&self, c: &Context<'_>, port: &Id, address: Ipv4Addr, mac: &str) -> bool {
        c.project
            .links
            .iter()
            .filter(|link| link.endpoints.contains(port))
            .flat_map(|link| &link.endpoints)
            .filter(|peer| *peer != port)
            .any(|peer| {
                self.dhcp.assigned.get(peer).is_some_and(|lease| {
                    !lease.link_local && lease.expires_us.0 > c.now && lease.address == address
                }) && c.project.device_for_interface(peer).is_some_and(|device| {
                    device
                        .interfaces
                        .iter()
                        .any(|nic| &nic.id == peer && nic.mac.eq_ignore_ascii_case(mac))
                })
            })
    }

    pub(super) fn accept_arp_binding(
        &self,
        c: &mut Context<'_>,
        device: &Device,
        port: &Id,
        address: Ipv4Addr,
        mac: &str,
    ) -> bool {
        let Some(policy) = device.network.arp_policy.as_ref() else {
            return true;
        };
        let declared = policy.binding(port, address);
        let previous = declared.map(|entry| entry.mac.as_str()).or_else(|| {
            policy
                .detect_conflicts
                .then(|| self.arp.get(&(port.clone(), address)))
                .flatten()
                .filter(|entry| entry.expires_us.0 > c.now)
                .map(|entry| entry.mac.as_str())
        });
        if previous.is_some_and(|old| !old.eq_ignore_ascii_case(mac)) {
            c.fact(
                "arp.protection.conflict",
                &device.id,
                json!({
                    "interface":port, "address":address, "mac":mac, "previous_mac":previous,
                }),
            );
            if declared.is_some() {
                c.fact(
                    "arp.protection.dropped",
                    &device.id,
                    json!({
                        "interface":port, "address":address, "mac":mac, "rule":"static_binding",
                    }),
                );
                return false;
            }
        }
        true
    }
}
