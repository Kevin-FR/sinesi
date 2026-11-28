use super::*;

pub(super) const MAX_DEMO_TRANSITS: u8 = 24;

/// Legacy keys retain their two-field checkpoint representation.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(untagged)]
pub enum SatKey {
    Legacy(Id, String),
    Vlan(Id, u16, String),
}
impl SatKey {
    pub(super) fn new(switch: &Id, vlan: Option<u16>, mac: &str) -> Self {
        match vlan {
            Some(vid) => Self::Vlan(switch.clone(), vid, mac.to_owned()),
            None => Self::Legacy(switch.clone(), mac.to_owned()),
        }
    }

    pub fn fields(&self) -> (&Id, Option<u16>, &str) {
        match self {
            Self::Legacy(device, mac) => (device, None, mac),
            Self::Vlan(device, vid, mac) => (device, Some(*vid), mac),
        }
    }
}

pub(super) fn enabled(project: &Project) -> Option<&SwitchingConfig> {
    project
        .switching
        .as_ref()
        .filter(|config| config.uses_vlan())
}

fn mode<'a>(switching: &'a SwitchingConfig, port: &Id) -> &'a VlanPort {
    switching
        .ports
        .get(port)
        .map(|config| &config.vlan)
        .unwrap_or(&VlanPort::Access { vid: 1 })
}

pub(super) fn ingress_vlan(
    switching: &SwitchingConfig,
    port: &Id,
    tag: Option<u16>,
) -> Result<u16, &'static str> {
    match (mode(switching, port), tag) {
        (VlanPort::Access { vid }, None) => Ok(*vid),
        (VlanPort::Access { .. }, Some(_)) => Err("vlan.ingress_mismatch"),
        (VlanPort::Trunk { native, .. }, None) => Ok(*native),
        (VlanPort::Trunk { allowed, .. }, Some(vid)) if allowed.contains(&vid) => Ok(vid),
        (VlanPort::Trunk { .. }, Some(_)) => Err("vlan.not_allowed"),
    }
}

pub(super) fn egress_vlan(
    switching: &SwitchingConfig,
    port: &Id,
    vlan: u16,
) -> Result<Option<u16>, Option<&'static str>> {
    match mode(switching, port) {
        VlanPort::Access { vid } if *vid == vlan => Ok(None),
        VlanPort::Access { .. } => Err(None),
        VlanPort::Trunk { allowed, native } if allowed.contains(&vlan) => {
            Ok((vlan != *native).then_some(vlan))
        }
        VlanPort::Trunk { .. } => Err(Some("vlan.not_allowed")),
    }
}

pub(super) fn with_vlan(mut payload: Value, vlan: Option<u16>) -> Value {
    if let Some(vid) = vlan {
        payload["vlan"] = json!(vid);
    }
    payload
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_learned_address_has_independent_ports_and_expiry_per_vlan() {
        let project: Project =
            serde_json::from_str(include_str!("../../../fixtures/valid/vlan-access.json")).unwrap();
        let mut net = Network::default();
        let id = |value| Id::new(value).unwrap();
        let mac = "02:00:cc:00:00:01";
        for (frame_id, ingress) in [(1, "switch-a-p0"), (2, "switch-a-p2")] {
            net.process(
                &project,
                0,
                &Event {
                    correlation: id("test-learning"),
                    action: Action::Receive {
                        interface: id(ingress),
                        link: id("test-segment"),
                        frame: Frame {
                            frame_id: Decimal(frame_id),
                            source_mac: mac.into(),
                            destination_mac: BROADCAST.into(),
                            ether_type: Some(0x0806),
                            llc: None,
                            vlan: None,
                            payload: Payload::Arp {
                                operation: 1,
                                sender_mac: mac.into(),
                                sender_ip: Ipv4Addr::new(192, 168, 1, 2),
                                target_mac: "00:00:00:00:00:00".into(),
                                target_ip: Ipv4Addr::new(192, 168, 1, 3),
                            },
                            remaining_hops: 64,
                        },
                    },
                },
            )
            .unwrap();
        }
        let switch = id("switch-a");
        let key = |vid| SatKey::new(&switch, Some(vid), mac);
        assert_eq!(net.sat.len(), 2);
        assert_eq!(net.sat[&key(10)].interface, id("switch-a-p0"));
        assert_eq!(net.sat[&key(20)].interface, id("switch-a-p2"));
        let expires = net.sat[&key(10)].expires_us.0;
        net.process(
            &project,
            expires,
            &Event {
                correlation: id("expiry"),
                action: Action::SatExpire {
                    device: switch.clone(),
                    vlan: Some(10),
                    mac: mac.into(),
                    expires,
                },
            },
        )
        .unwrap();
        assert!(!net.sat.contains_key(&key(10)));
        assert!(net.sat.contains_key(&key(20)));
    }
}
