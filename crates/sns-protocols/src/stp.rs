//! Single-instance spanning tree on the network scheduler.
use super::*;

const SECOND: u64 = 1_000_000;
const MULTICAST: &str = "01:80:c2:00:00:00";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BridgeId {
    pub priority: u16,
    pub mac: u64,
}
impl std::fmt::Display for BridgeId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{} / {:012x}", self.priority, self.mac)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Bpdu {
    Configuration(ConfigurationBpdu),
    TopologyChange {
        sender: BridgeId,
        port: u16,
    },
    Agreement {
        sender: BridgeId,
        target: BridgeId,
        port: u16,
        proposal: Decimal,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigurationBpdu {
    pub root: BridgeId,
    pub cost: u32,
    pub sender: BridgeId,
    pub port: u16,
    pub message_age_us: Decimal,
    pub timers: StpTimers,
    pub tc: bool,
    pub tca: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<Decimal>,
}
impl ConfigurationBpdu {
    fn vector(&self) -> (BridgeId, u32, BridgeId, u16) {
        (self.root, self.cost, self.sender, self.port)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Llc {
    pub dsap: u8,
    pub ssap: u8,
    pub control: u8,
}
pub(super) const SAP: Llc = Llc {
    dsap: 0x42,
    ssap: 0x42,
    control: 0x03,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PortState {
    Disabled,
    Blocking,
    Listening,
    Discarding,
    Learning,
    Forwarding,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PortRole {
    Disabled,
    Root,
    Designated,
    Blocked,
    Alternate,
}

#[derive(Clone, Debug)]
pub struct StpPortView {
    pub device: Id,
    pub interface: Id,
    pub bridge: BridgeId,
    pub root: BridgeId,
    pub root_cost: u32,
    pub role: PortRole,
    pub state: PortState,
    pub transition_us: Option<Decimal>,
    pub edge: bool,
}

#[derive(Clone, Debug, Serialize)]
struct Received {
    bpdu: ConfigurationBpdu,
    at_us: u64,
    expires_us: u64,
}

#[derive(Clone, Debug, Serialize)]
struct Port {
    number: u16,
    role: PortRole,
    state: PortState,
    transition_us: Option<u64>,
    received: Option<Received>,
    acknowledge_change: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    rapid: Option<RapidPort>,
}

#[derive(Clone, Debug, Serialize)]
struct RapidPort {
    point_to_point: bool,
    edge: bool,
    generation: u64,
    accepted: Option<Decimal>,
}

impl Port {
    fn synchronize(&mut self) {
        if let Some(rapid) = &mut self.rapid {
            rapid.generation += 1;
            rapid.accepted = None;
            self.transition_us = None;
            self.state = PortState::Discarding;
        }
    }

    fn point_to_point(&self) -> bool {
        self.rapid
            .as_ref()
            .is_some_and(|rapid| rapid.point_to_point)
    }
}

#[derive(Clone, Debug, Serialize)]
struct Bridge {
    id: BridgeId,
    root: BridgeId,
    root_cost: u32,
    root_port: Option<Id>,
    ports: BTreeMap<Id, Port>,
    change_until_us: u64,
    pending_change: bool,
    root_change_seen: bool,
}

#[derive(Clone, Default, Serialize)]
pub(super) struct State(BTreeMap<Id, Bridge>);
impl State {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn port_state(&self, bridge: &Id, port: &Id) -> PortState {
        self.0
            .get(bridge)
            .and_then(|bridge| bridge.ports.get(port))
            .map_or(PortState::Disabled, |port| port.state)
    }
}

pub(super) fn config(project: &Project) -> Option<&SpanningTreeConfig> {
    project.switching.as_ref()?.stp.as_ref()
}

impl Bridge {
    fn topology_change_active(&self, now: u64) -> bool {
        self.change_until_us > now || self.root_change_seen
    }
}

impl Network {
    pub fn spanning_tree_ports(&self) -> Vec<StpPortView> {
        self.stp
            .0
            .iter()
            .flat_map(|(device, bridge)| {
                bridge.ports.iter().map(|(interface, port)| StpPortView {
                    device: device.clone(),
                    interface: interface.clone(),
                    bridge: bridge.id,
                    root: bridge.root,
                    root_cost: bridge.root_cost,
                    role: port.role,
                    state: port.state,
                    transition_us: port.transition_us.map(Decimal),
                    edge: port.rapid.as_ref().is_some_and(|rapid| rapid.edge),
                })
            })
            .collect()
    }

    pub(super) fn stp_start(&mut self, c: &mut Context<'_>) -> Result<(), Diagnostic> {
        let Some(config) = config(c.project) else {
            return Ok(());
        };
        for device in c
            .project
            .devices
            .iter()
            .filter(|device| device.kind == DeviceKind::Switch)
        {
            let Some(mac) = device
                .interfaces
                .iter()
                .map(|nic| u64::from_str_radix(&nic.mac.replace(':', ""), 16).unwrap())
                .min()
            else {
                continue;
            };
            let id = BridgeId {
                priority: config.priority(&device.id),
                mac,
            };
            let mut interface_ids: Vec<_> = device.interfaces.iter().map(|nic| &nic.id).collect();
            interface_ids.sort();
            let ports = interface_ids
                .into_iter()
                .enumerate()
                .map(|(index, port)| {
                    let link = c
                        .project
                        .links
                        .iter()
                        .find(|link| link.endpoints.contains(port));
                    let active = link.is_some();
                    let rapid = config.rapid.then(|| RapidPort {
                        point_to_point: link
                            .and_then(|link| link.endpoints.iter().find(|peer| *peer != port))
                            .and_then(|peer| c.project.device_for_interface(peer))
                            .is_some_and(|peer| peer.kind == DeviceKind::Switch),
                        edge: config.edge_ports.contains(port),
                        generation: 1,
                        accepted: None,
                    });
                    (
                        port.clone(),
                        Port {
                            number: (index + 1) as u16,
                            role: if active {
                                PortRole::Designated
                            } else {
                                PortRole::Disabled
                            },
                            state: match (active, &rapid) {
                                (false, _) => PortState::Disabled,
                                (true, Some(rapid)) if rapid.edge => PortState::Forwarding,
                                (true, Some(_)) => PortState::Discarding,
                                (true, None) => PortState::Listening,
                            },
                            transition_us: None,
                            received: None,
                            acknowledge_change: false,
                            rapid,
                        },
                    )
                })
                .collect();
            self.stp.0.insert(
                device.id.clone(),
                Bridge {
                    id,
                    root: id,
                    root_cost: 0,
                    root_port: None,
                    ports,
                    change_until_us: 0,
                    pending_change: false,
                    root_change_seen: false,
                },
            );
        }
        let devices: Vec<_> = self.stp.0.keys().cloned().collect();
        for device in devices {
            c.fact("stp.root_changed", &device,
                json!({"bridge":self.stp.0[&device].id,"root":self.stp.0[&device].root,"cost":0,"port":null}));
            for (port, state) in &mut self.stp.0.get_mut(&device).unwrap().ports {
                Self::stp_port_transition(c, config.timers, &device, port, state)?;
            }
            self.stp_hello(c, &device)?;
        }
        Ok(())
    }

    pub(super) fn stp_hello(&mut self, c: &mut Context<'_>, device: &Id) -> Result<(), Diagnostic> {
        if let Some(config) = config(c.project) {
            self.stp_notify_root(c, device)?;
            self.stp_advertise(c, device, config.timers)?;
            c.timer(
                SECOND * u64::from(config.timers.hello_s),
                Action::StpHello {
                    device: device.clone(),
                },
            )?;
        }
        Ok(())
    }

    fn stp_advertise(
        &mut self,
        c: &mut Context<'_>,
        device: &Id,
        timers: StpTimers,
    ) -> Result<(), Diagnostic> {
        let bridge = &self.stp.0[device];
        let synchronized = bridge
            .root_port
            .as_ref()
            .is_none_or(|port| bridge.ports[port].state == PortState::Forwarding);
        let age = bridge
            .root_port
            .as_ref()
            .and_then(|port| bridge.ports[port].received.as_ref())
            .map_or(0, |message| {
                message.bpdu.message_age_us.0 + (c.now - message.at_us) + SECOND
            });
        if age >= SECOND * u64::from(timers.max_age_s) {
            return Ok(());
        }
        let advertisements: Vec<_> = bridge
            .ports
            .iter()
            .filter(|(_, port)| port.role == PortRole::Designated)
            .filter(|(_, port)| !port.rapid.as_ref().is_some_and(|rapid| rapid.edge))
            .map(|(id, port)| {
                (
                    id.clone(),
                    Bpdu::Configuration(ConfigurationBpdu {
                        root: bridge.root,
                        cost: bridge.root_cost,
                        sender: bridge.id,
                        port: port.number,
                        message_age_us: Decimal(age),
                        timers,
                        tc: bridge.topology_change_active(c.now),
                        tca: port.acknowledge_change,
                        proposal: port
                            .rapid
                            .as_ref()
                            .filter(|rapid| {
                                rapid.point_to_point
                                    && synchronized
                                    && port.state == PortState::Discarding
                            })
                            .map(|rapid| Decimal(rapid.generation)),
                    }),
                )
            })
            .collect();
        let owner = c.project.device(device).unwrap();
        for (port, bpdu) in advertisements {
            let nic = owner.interfaces.iter().find(|nic| nic.id == port).unwrap();
            let frame = self.frame(
                nic.mac.to_ascii_lowercase(),
                MULTICAST.to_owned(),
                Payload::Bpdu { bpdu },
            )?;
            self.send(c, &port, frame);
            self.stp
                .0
                .get_mut(device)
                .unwrap()
                .ports
                .get_mut(&port)
                .unwrap()
                .acknowledge_change = false;
        }
        Ok(())
    }

    pub(super) fn stp_receive(
        &mut self,
        c: &mut Context<'_>,
        device: &Id,
        port: &Id,
        message: &Bpdu,
    ) -> Result<(), Diagnostic> {
        let Some(config) = config(c.project) else {
            return Ok(());
        };
        let bpdu = match message {
            Bpdu::Configuration(bpdu) => bpdu,
            Bpdu::Agreement { .. } => {
                return self.rstp_receive_agreement(c, device, port, message);
            }
            Bpdu::TopologyChange { .. } => {
                return self.stp_receive_notification(c, device, port, message);
            }
        };
        let Some(bridge) = self.stp.0.get_mut(device) else {
            return Ok(());
        };
        if bridge.id == bpdu.sender || bpdu.timers != config.timers {
            return Ok(());
        }
        let Some(remaining) = (SECOND * u64::from(config.timers.max_age_s))
            .checked_sub(bpdu.message_age_us.0)
            .filter(|time| *time > 0)
        else {
            return Ok(());
        };
        let Some(port_state) = bridge
            .ports
            .get_mut(port)
            .filter(|port| port.role != PortRole::Disabled)
        else {
            return Ok(());
        };
        let deadline = c
            .now
            .checked_add(remaining)
            .ok_or_else(|| Diagnostic::new("simulation.time_overflow", "stp"))?;
        c.fact(
            "stp.bpdu.received",
            device,
            json!({"interface":port,"bpdu":message}),
        );
        port_state.received = Some(Received {
            bpdu: bpdu.clone(),
            at_us: c.now,
            expires_us: deadline,
        });
        c.timer(
            remaining,
            Action::StpExpire {
                device: device.clone(),
                port: port.clone(),
                deadline,
            },
        )?;
        self.stp_elect(c, device)?;
        if config.rapid
            && let Some(proposal) = bpdu.proposal
        {
            self.rstp_receive_proposal(c, device, port, bpdu, proposal)?;
        }
        Ok(())
    }

    pub(super) fn stp_expire(
        &mut self,
        c: &mut Context<'_>,
        device: &Id,
        port: &Id,
        deadline: u64,
    ) -> Result<(), Diagnostic> {
        let Some(state) = self
            .stp
            .0
            .get_mut(device)
            .and_then(|bridge| bridge.ports.get_mut(port))
        else {
            return Ok(());
        };
        if state
            .received
            .as_ref()
            .is_none_or(|message| message.expires_us != deadline)
        {
            return Ok(());
        }
        state.received = None;
        c.fact("stp.bpdu.expired", device, json!({"interface":port}));
        self.stp_elect(c, device)
    }

    fn rstp_receive_proposal(
        &mut self,
        c: &mut Context<'_>,
        device: &Id,
        port: &Id,
        bpdu: &ConfigurationBpdu,
        proposal: Decimal,
    ) -> Result<(), Diagnostic> {
        let bridge = self.stp.0.get_mut(device).unwrap();
        let state = &bridge.ports[port];
        if state.role != PortRole::Root || !state.point_to_point() {
            return Ok(());
        }
        let new_proposal = state.rapid.as_ref().unwrap().accepted != Some(proposal);
        if new_proposal {
            for (id, state) in &mut bridge.ports {
                if state.role == PortRole::Designated && state.point_to_point() {
                    state.synchronize();
                    Self::stp_port_transition(c, bpdu.timers, device, id, state)?;
                }
            }
            let state = bridge.ports.get_mut(port).unwrap();
            state.rapid.as_mut().unwrap().accepted = Some(proposal);
            state.state = PortState::Forwarding;
            Self::stp_port_transition(c, bpdu.timers, device, port, state)?;
        }
        let message = Bpdu::Agreement {
            sender: bridge.id,
            target: bpdu.sender,
            port: bpdu.port,
            proposal,
        };
        let nic = c
            .project
            .device(device)
            .unwrap()
            .interfaces
            .iter()
            .find(|nic| &nic.id == port)
            .unwrap();
        let frame = self.frame(
            nic.mac.to_ascii_lowercase(),
            MULTICAST.into(),
            Payload::Bpdu { bpdu: message },
        )?;
        self.send(c, port, frame);
        if new_proposal {
            self.stp_advertise(c, device, bpdu.timers)?;
        }
        Ok(())
    }

    fn rstp_receive_agreement(
        &mut self,
        c: &mut Context<'_>,
        device: &Id,
        port: &Id,
        message: &Bpdu,
    ) -> Result<(), Diagnostic> {
        let Bpdu::Agreement {
            target,
            port: target_port,
            proposal,
            ..
        } = message
        else {
            unreachable!();
        };
        let Some(config) = config(c.project).filter(|config| config.rapid) else {
            return Ok(());
        };
        let Some(bridge) = self
            .stp
            .0
            .get_mut(device)
            .filter(|bridge| bridge.id == *target)
        else {
            return Ok(());
        };
        if bridge
            .root_port
            .as_ref()
            .is_some_and(|port| bridge.ports[port].state != PortState::Forwarding)
        {
            return Ok(());
        }
        let Some(state) = bridge.ports.get_mut(port).filter(|state| {
            state.number == *target_port
                && state.role == PortRole::Designated
                && state.state == PortState::Discarding
                && state
                    .rapid
                    .as_ref()
                    .is_some_and(|rapid| rapid.point_to_point && rapid.generation == proposal.0)
        }) else {
            return Ok(());
        };
        c.fact(
            "stp.bpdu.received",
            device,
            json!({"interface":port,"bpdu":message}),
        );
        state.state = PortState::Forwarding;
        Self::stp_port_transition(c, config.timers, device, port, state)?;
        self.stp_note_change(c, device, "port_forwarding")
    }

    fn stp_elect(&mut self, c: &mut Context<'_>, device: &Id) -> Result<(), Diagnostic> {
        let Some(config) = config(c.project) else {
            return Ok(());
        };
        let bridge = self.stp.0.get_mut(device).unwrap();
        let root = bridge
            .ports
            .iter()
            .filter_map(|(id, port)| {
                let bpdu = &port
                    .received
                    .as_ref()
                    .filter(|heard| heard.expires_us > c.now)?
                    .bpdu;
                let port_cost = c
                    .project
                    .switching
                    .as_ref()
                    .and_then(|configuration| configuration.port(id))
                    .map_or(19, |configuration| configuration.cost);
                (bpdu.root < bridge.id).then_some((
                    bpdu.root,
                    bpdu.cost + u32::from(port_cost),
                    bpdu.sender,
                    bpdu.port,
                    port.number,
                    id.clone(),
                ))
            })
            .min();
        let (root, cost, port) = root.map_or((bridge.id, 0, None), |(root, cost, _, _, _, id)| {
            (root, cost, Some(id))
        });
        let root_changed =
            (bridge.root, bridge.root_cost, &bridge.root_port) != (root, cost, &port);
        let mut changed = root_changed;
        if changed {
            bridge.root = root;
            bridge.root_cost = cost;
            bridge.root_port = port;
            c.fact(
                "stp.root_changed",
                device,
                json!({"bridge":bridge.id,"root":root,"cost":cost,"port":bridge.root_port}),
            );
        }
        let mut blocked_forwarding = false;
        for (id, state) in &mut bridge.ports {
            if state.role == PortRole::Disabled {
                continue;
            }
            let role = if bridge.root_port.as_ref() == Some(id) {
                PortRole::Root
            } else if state.received.as_ref().is_some_and(|heard| {
                heard.expires_us > c.now
                    && heard.bpdu.vector() < (root, cost, bridge.id, state.number)
            }) {
                if config.rapid {
                    PortRole::Alternate
                } else {
                    PortRole::Blocked
                }
            } else {
                PortRole::Designated
            };
            if state.point_to_point() && (role != state.role || root_changed) {
                blocked_forwarding |= state.state == PortState::Forwarding;
                state.role = role;
                state.synchronize();
                Self::stp_port_transition(c, config.timers, device, id, state)?;
                changed = true;
            } else if role != state.role {
                blocked_forwarding |=
                    role == PortRole::Blocked && state.state == PortState::Forwarding;
                state.role = role;
                match (role, state.state) {
                    (PortRole::Blocked, _) => state.state = PortState::Blocking,
                    (_, PortState::Blocking) => state.state = PortState::Listening,
                    _ => {}
                }
                Self::stp_port_transition(c, config.timers, device, id, state)?;
                changed = true;
            }
        }
        self.stp_follow_root(c, device)?;
        if changed {
            self.stp_advertise(c, device, config.timers)?;
        }
        if blocked_forwarding {
            self.stp_note_change(c, device, "port_blocked")?;
        }
        Ok(())
    }

    fn stp_port_transition(
        c: &mut Context<'_>,
        timers: StpTimers,
        device: &Id,
        port: &Id,
        state: &mut Port,
    ) -> Result<(), Diagnostic> {
        let delay = SECOND * u64::from(timers.forward_delay_s);
        let mut transition = None;
        if (matches!(state.state, PortState::Listening | PortState::Learning)
            || state.state == PortState::Discarding && !state.point_to_point())
            && state.transition_us.is_none()
        {
            let deadline = c
                .now
                .checked_add(delay)
                .ok_or_else(|| Diagnostic::new("simulation.time_overflow", "stp"))?;
            state.transition_us = Some(deadline);
            transition = Some(deadline);
        } else if matches!(
            state.state,
            PortState::Blocking | PortState::Disabled | PortState::Forwarding
        ) {
            state.transition_us = None;
        }
        let mut payload = json!({"interface":port,"role":state.role,"state":state.state,"transition_us":state.transition_us.map(Decimal)});
        if let Some(rapid) = &state.rapid {
            payload["edge"] = json!(rapid.edge);
        }
        c.fact("stp.port_state", device, payload);
        if let Some(deadline) = transition {
            c.timer(
                delay,
                Action::StpTransition {
                    device: device.clone(),
                    port: port.clone(),
                    deadline,
                },
            )?;
        }
        Ok(())
    }

    pub(super) fn stp_advance(
        &mut self,
        c: &mut Context<'_>,
        device: &Id,
        port: &Id,
        deadline: u64,
    ) -> Result<(), Diagnostic> {
        let Some(config) = config(c.project) else {
            return Ok(());
        };
        let Some(state) = self
            .stp
            .0
            .get_mut(device)
            .and_then(|bridge| bridge.ports.get_mut(port))
        else {
            return Ok(());
        };
        if state.transition_us != Some(deadline) {
            return Ok(());
        }
        state.transition_us = None;
        state.state = match state.state {
            PortState::Listening | PortState::Discarding => PortState::Learning,
            PortState::Learning => PortState::Forwarding,
            _ => return Ok(()),
        };
        let now_forwarding = state.state == PortState::Forwarding;
        Self::stp_port_transition(c, config.timers, device, port, state)?;
        if now_forwarding {
            self.stp_note_change(c, device, "port_forwarding")?;
        }
        Ok(())
    }

    pub(super) fn stp_retention(&self, c: &Context<'_>, device: &Id, normal: u64) -> u64 {
        let Some(config) = config(c.project) else {
            return normal;
        };
        if self
            .stp
            .0
            .get(device)
            .is_some_and(|bridge| bridge.topology_change_active(c.now))
        {
            normal.min(SECOND * u64::from(config.timers.forward_delay_s))
        } else {
            normal
        }
    }

    fn stp_follow_root(&mut self, c: &mut Context<'_>, device: &Id) -> Result<(), Diagnostic> {
        let bridge = self.stp.0.get_mut(device).unwrap();
        let message = bridge
            .root_port
            .as_ref()
            .and_then(|port| bridge.ports[port].received.as_ref());
        if message.is_none_or(|message| message.bpdu.tca) {
            bridge.pending_change = false;
        }
        let tc = message.is_some_and(|message| message.bpdu.tc);
        let first = tc && !bridge.root_change_seen;
        bridge.root_change_seen = tc;
        if first {
            self.stp_age_sat(c, device)?;
        }
        Ok(())
    }

    fn stp_receive_notification(
        &mut self,
        c: &mut Context<'_>,
        device: &Id,
        port: &Id,
        bpdu: &Bpdu,
    ) -> Result<(), Diagnostic> {
        let Some(bridge) = self.stp.0.get_mut(device) else {
            return Ok(());
        };
        let Some(state) = bridge
            .ports
            .get_mut(port)
            .filter(|state| state.role == PortRole::Designated)
        else {
            return Ok(());
        };
        let Bpdu::TopologyChange { sender, .. } = bpdu else {
            return Ok(());
        };
        if &bridge.id == sender {
            return Ok(());
        }
        state.acknowledge_change = true;
        c.fact(
            "stp.bpdu.received",
            device,
            json!({"interface":port,"bpdu":bpdu}),
        );
        self.stp_note_change(c, device, "notification")?;
        self.stp_advertise(c, device, config(c.project).unwrap().timers)
    }

    fn stp_note_change(
        &mut self,
        c: &mut Context<'_>,
        device: &Id,
        reason: &'static str,
    ) -> Result<(), Diagnostic> {
        let timers = config(c.project).unwrap().timers;
        let window = SECOND * (u64::from(timers.max_age_s) + u64::from(timers.forward_delay_s));
        let deadline = c
            .now
            .checked_add(window)
            .ok_or_else(|| Diagnostic::new("simulation.time_overflow", "stp"))?;
        let bridge = self.stp.0.get_mut(device).unwrap();
        if bridge.change_until_us == deadline {
            return Ok(());
        }
        bridge.change_until_us = deadline;
        bridge.pending_change = bridge.root_port.is_some();
        c.fact(
            "stp.topology_change",
            device,
            json!({
                "reason":reason, "until_us":Decimal(deadline), "root":bridge.root,
            }),
        );
        self.stp_age_sat(c, device)?;
        self.stp_notify_root(c, device)
    }

    fn stp_notify_root(&mut self, c: &mut Context<'_>, device: &Id) -> Result<(), Diagnostic> {
        let bridge = &self.stp.0[device];
        if let Some(port) = bridge.root_port.clone().filter(|_| bridge.pending_change) {
            let source = c
                .project
                .device(device)
                .unwrap()
                .interfaces
                .iter()
                .find(|nic| nic.id == port)
                .unwrap()
                .mac
                .to_ascii_lowercase();
            let frame = self.frame(
                source,
                MULTICAST.to_owned(),
                Payload::Bpdu {
                    bpdu: Bpdu::TopologyChange {
                        sender: bridge.id,
                        port: bridge.ports[&port].number,
                    },
                },
            )?;
            self.send(c, &port, frame);
        }
        Ok(())
    }

    fn stp_age_sat(&mut self, c: &mut Context<'_>, device: &Id) -> Result<(), Diagnostic> {
        let delay = if config(c.project).is_some_and(|config| config.rapid) {
            0
        } else {
            self.stp_retention(c, device, u64::MAX)
        };
        let expires = c
            .now
            .checked_add(delay)
            .ok_or_else(|| Diagnostic::new("simulation.time_overflow", "stp"))?;
        let mut expired_early = Vec::new();
        for (key, entry) in &mut self.sat {
            let (owner, vlan, mac) = key.fields();
            if owner == device && entry.expires_us.0 > expires {
                entry.expires_us = Decimal(expires);
                expired_early.push(Action::SatExpire {
                    device: device.clone(),
                    mac: mac.into(),
                    expires,
                    vlan,
                });
            }
        }
        if !expired_early.is_empty() {
            c.fact(
                "stp.sat.shortened",
                device,
                json!({
                    "count":expired_early.len(), "expires_us":Decimal(expires),
                }),
            );
            for action in expired_early {
                c.timer(delay, action)?;
            }
        }
        Ok(())
    }
}
