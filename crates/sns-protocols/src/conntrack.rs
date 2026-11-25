//! IPv4 state for the opt-in firewall. All changes and deadlines use the
//! same network transaction and scheduler as the forwarding decision.
use super::*;

const OPEN_US: u64 = 10_000_000;
const TCP_US: u64 = 60_000_000;
const UDP_US: u64 = 15_000_000;
const ECHO_US: u64 = 5_000_000;
const MAX_PER_DEVICE: usize = 1024;
const MAX_TOTAL: usize = 65_536;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
enum Protocol {
    Tcp,
    Udp,
    Echo(Id),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
struct Key {
    protocol: Protocol,
    from: (Ipv4Addr, u16),
    to: (Ipv4Addr, u16),
}

enum Signal {
    Tcp(TcpFlags),
    Udp,
    EchoRequest,
    EchoReply,
}

fn packet(payload: &Payload) -> Option<(Key, Signal)> {
    let (protocol, source, destination, signal) = match payload {
        Payload::Ipv4Transport {
            source,
            destination,
            packet,
            ..
        } => match packet {
            TransportPacket::Tcp(segment) => (
                Protocol::Tcp,
                (*source, segment.source_port),
                (*destination, segment.destination_port),
                Signal::Tcp(segment.flags),
            ),
            TransportPacket::Udp {
                source_port,
                destination_port,
                ..
            } => (
                Protocol::Udp,
                (*source, *source_port),
                (*destination, *destination_port),
                Signal::Udp,
            ),
        },
        Payload::Ipv4 {
            source,
            destination,
            icmp,
            ..
        } if matches!(icmp.message_type, 0 | 8) => (
            Protocol::Echo(icmp.identifier.clone()),
            (*source, 0),
            (*destination, 0),
            if icmp.message_type == 8 {
                Signal::EchoRequest
            } else {
                Signal::EchoReply
            },
        ),
        _ => return None,
    };
    Some((
        Key {
            protocol,
            from: source,
            to: destination,
        },
        signal,
    ))
}

impl Key {
    fn reverse(&self) -> Self {
        Self {
            protocol: self.protocol.clone(),
            from: self.to,
            to: self.from,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Opening { reply: bool },
    Tcp,
    Closing { fin: [bool; 2], ack: [bool; 2] },
    Udp,
    Echo,
}

impl Phase {
    fn timeout(self) -> u64 {
        match self {
            Self::Opening { .. } | Self::Closing { .. } => OPEN_US,
            Self::Tcp => TCP_US,
            Self::Udp => UDP_US,
            Self::Echo => ECHO_US,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
struct Alias {
    id: u64,
    forward: bool,
}

#[derive(Clone, Debug, Serialize)]
struct Entry {
    key: Key,
    phase: Phase,
    expires_us: u64,
    aliases: Vec<Key>,
}

#[derive(Clone, Default, Serialize)]
pub(super) struct State {
    sequence: u64,
    entries: BTreeMap<(Id, u64), Entry>,
    index: BTreeMap<(Id, Key), Alias>,
    counts: BTreeMap<Id, usize>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConnectionView {
    pub device: Id,
    pub id: Decimal,
    pub protocol: &'static str,
    pub source: Ipv4Addr,
    pub source_port: Option<u16>,
    pub destination: Ipv4Addr,
    pub destination_port: Option<u16>,
    pub phase: &'static str,
    pub expires_us: Decimal,
}

impl Network {
    pub(super) fn observe_local_packet(
        &mut self,
        c: &mut Context<'_>,
        host: &Device,
        payload: &Payload,
    ) -> Result<(), Diagnostic> {
        if host
            .network
            .firewall
            .as_ref()
            .is_none_or(|config| !config.enabled || !config.stateful)
        {
            return Ok(());
        }
        let plan = self.conntrack.plan(&host.id, payload, c.now);
        if plan.class != Class::Invalid && !(plan.opens() && self.conntrack.is_full(&host.id)) {
            self.conntrack.apply(c, &host.id, plan)?;
        }
        Ok(())
    }

    pub fn tracked_connections(&self, device_scope: Option<&Id>) -> Vec<ConnectionView> {
        self.conntrack
            .entries
            .iter()
            .filter(|((device, _), _)| device_scope.is_none_or(|wanted| wanted == device))
            .map(|((device, id), entry)| {
                let protocol = match entry.key.protocol {
                    Protocol::Tcp => "tcp",
                    Protocol::Udp => "udp",
                    Protocol::Echo(_) => "icmp",
                };
                let phase = match entry.phase {
                    Phase::Opening { .. } => "conntrack.new",
                    Phase::Closing { .. } => "conntrack.closing",
                    _ => "conntrack.established",
                };
                ConnectionView {
                    device: device.clone(),
                    id: Decimal(*id),
                    protocol,
                    source: entry.key.from.0,
                    source_port: (entry.key.from.1 != 0).then_some(entry.key.from.1),
                    destination: entry.key.to.0,
                    destination_port: (entry.key.to.1 != 0).then_some(entry.key.to.1),
                    phase,
                    expires_us: Decimal(entry.expires_us),
                }
            })
            .collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    New,
    Established,
    Related,
    Closing,
    Invalid,
    Full,
}
impl Class {
    pub(super) fn reason(self) -> &'static str {
        match self {
            Self::New => "conntrack.new",
            Self::Established => "conntrack.established",
            Self::Related => "conntrack.related",
            Self::Closing => "conntrack.closing",
            Self::Invalid => "conntrack.invalid",
            Self::Full => "conntrack.table_full",
        }
    }
}

enum Update {
    Open(Key, Phase),
    Touch(u64, Phase),
    Close(u64),
    None,
}

pub(super) struct Plan {
    pub class: Class,
    pub id: Option<u64>,
    update: Update,
}
impl Plan {
    fn passive(class: Class, id: Option<u64>) -> Self {
        Self {
            class,
            id,
            update: Update::None,
        }
    }
    pub(super) fn opens(&self) -> bool {
        matches!(self.update, Update::Open(..))
    }
}

impl State {
    pub(super) fn is_empty(&self) -> bool {
        self.sequence == 0
    }

    pub(super) fn is_full(&self, device: &Id) -> bool {
        self.entries.len() >= MAX_TOTAL
            || self.counts.get(device).copied().unwrap_or_default() >= MAX_PER_DEVICE
    }

    fn find(&self, device: &Id, key: &Key, now: u64) -> Option<(Alias, &Entry)> {
        let alias = *self.index.get(&(device.clone(), key.clone()))?;
        let entry = self.entries.get(&(device.clone(), alias.id))?;
        (entry.expires_us > now).then_some((alias, entry))
    }

    pub(super) fn plan(&self, device: &Id, payload: &Payload, now: u64) -> Plan {
        if let Payload::Ipv4 {
            destination, icmp, ..
        } = payload
            && matches!(icmp.message_type, 3 | 11)
        {
            return icmp
                .quoted
                .as_deref()
                .and_then(packet)
                .filter(|(key, _)| key.from.0 == *destination)
                .and_then(|(key, _)| self.find(device, &key, now))
                .map_or_else(
                    || Plan::passive(Class::Invalid, None),
                    |(alias, _)| Plan::passive(Class::Related, Some(alias.id)),
                );
        }
        let Some((key, signal)) = packet(payload) else {
            return Plan::passive(Class::Invalid, None);
        };
        if key.from == key.to
            || (key.from.1 == 0 || key.to.1 == 0) && !matches!(key.protocol, Protocol::Echo(_))
        {
            return Plan::passive(Class::Invalid, None);
        }
        if let Some((alias, entry)) = self.find(device, &key, now) {
            let (class, update) = transition(alias, entry.phase, signal);
            return Plan {
                class,
                id: Some(alias.id),
                update,
            };
        }
        let phase = match signal {
            Signal::Tcp(TcpFlags {
                syn: true,
                ack: false,
                fin: false,
                rst: false,
            }) => Phase::Opening { reply: false },
            Signal::Udp => Phase::Udp,
            Signal::EchoRequest => Phase::Echo,
            _ => return Plan::passive(Class::Invalid, None),
        };
        Plan {
            class: Class::New,
            id: None,
            update: Update::Open(key, phase),
        }
    }

    fn add_alias(&mut self, device: &Id, alias: Alias, key: Key) {
        let reverse = key.reverse();
        if self.index.contains_key(&(device.clone(), key.clone()))
            || self.index.contains_key(&(device.clone(), reverse.clone()))
        {
            return;
        }
        let Some(entry) = self.entries.get_mut(&(device.clone(), alias.id)) else {
            return;
        };
        if entry.aliases.len() >= 3 {
            return;
        }
        entry.aliases.push(key.clone());
        self.index.insert((device.clone(), key), alias);
        self.index.insert(
            (device.clone(), reverse),
            Alias {
                forward: !alias.forward,
                ..alias
            },
        );
    }

    pub(super) fn translated(&mut self, now: u64, device: &Id, before: &Payload, after: &Payload) {
        if self.entries.is_empty() {
            return;
        }
        if let Some(((key, _), (translated, _))) = packet(before).zip(packet(after))
            && key != translated
            && let Some((alias, _)) = self.find(device, &key, now)
        {
            self.add_alias(device, alias, translated);
        }
    }

    pub(super) fn apply(
        &mut self,
        c: &mut Context<'_>,
        device: &Id,
        plan: Plan,
    ) -> Result<Option<u64>, Diagnostic> {
        match plan.update {
            Update::Open(key, phase) => {
                let id = self
                    .sequence
                    .checked_add(1)
                    .ok_or_else(|| Diagnostic::new("simulation.sequence_overflow", "conntrack"))?;
                let expires_us = deadline(c.now, phase)?;
                self.sequence = id;
                if let Some(alias) = self.index.get(&(device.clone(), key.clone())).copied() {
                    self.remove(device, alias.id);
                }
                self.entries.insert(
                    (device.clone(), id),
                    Entry {
                        key: key.clone(),
                        phase,
                        expires_us,
                        aliases: Vec::new(),
                    },
                );
                self.add_alias(device, Alias { id, forward: true }, key);
                *self.counts.entry(device.clone()).or_default() += 1;
                c.timer(
                    phase.timeout(),
                    Action::ConntrackExpire {
                        device: device.clone(),
                        id,
                    },
                )?;
                Ok(Some(id))
            }
            Update::Touch(id, phase) => {
                let entry = self.entries.get_mut(&(device.clone(), id)).unwrap();
                entry.phase = phase;
                let before = entry.expires_us;
                entry.expires_us = deadline(c.now, phase)?;
                if entry.expires_us < before {
                    c.timer(
                        phase.timeout(),
                        Action::ConntrackExpire {
                            device: device.clone(),
                            id,
                        },
                    )?;
                }
                Ok(Some(id))
            }
            Update::Close(id) => {
                self.remove(device, id);
                Ok(Some(id))
            }
            Update::None => Ok(plan.id),
        }
    }

    fn remove(&mut self, device: &Id, id: u64) {
        if let Some(entry) = self.entries.remove(&(device.clone(), id)) {
            for key in entry.aliases {
                let reverse = key.reverse();
                self.index.remove(&(device.clone(), key));
                self.index.remove(&(device.clone(), reverse));
            }
            let count = self.counts.get_mut(device).unwrap();
            *count -= 1;
            if *count == 0 {
                self.counts.remove(device);
            }
        }
    }

    pub(super) fn purge(&mut self, c: &mut Context<'_>, device: &Id) {
        let ids: Vec<_> = self
            .entries
            .keys()
            .filter(|(owner, _)| owner == device)
            .map(|(_, id)| *id)
            .collect();
        if !ids.is_empty() {
            c.fact("conntrack.cleared", device, json!({"count":ids.len()}));
            for id in ids {
                self.remove(device, id);
            }
        }
    }

    pub(super) fn expire(
        &mut self,
        c: &mut Context<'_>,
        device: &Id,
        id: u64,
    ) -> Result<(), Diagnostic> {
        if let Some(entry) = self.entries.get(&(device.clone(), id)) {
            if entry.expires_us > c.now {
                c.timer(
                    entry.expires_us - c.now,
                    Action::ConntrackExpire {
                        device: device.clone(),
                        id,
                    },
                )?;
            } else {
                self.remove(device, id);
                c.fact(
                    "conntrack.expired",
                    device,
                    json!({"connection":Decimal(id)}),
                );
            }
        }
        Ok(())
    }
}

fn deadline(now: u64, phase: Phase) -> Result<u64, Diagnostic> {
    now.checked_add(phase.timeout())
        .ok_or_else(|| Diagnostic::new("simulation.time_overflow", "conntrack"))
}

fn transition(alias: Alias, phase: Phase, signal: Signal) -> (Class, Update) {
    let id = alias.id;
    let forward = alias.forward;
    match (phase, signal) {
        (Phase::Udp, Signal::Udp) => (Class::Established, Update::Touch(id, phase)),
        (Phase::Echo, Signal::EchoRequest) if forward => (Class::New, Update::Touch(id, phase)),
        (Phase::Echo, Signal::EchoReply) if !forward => (Class::Established, Update::None),
        (_, Signal::Tcp(flags)) if flags.syn && (flags.fin || flags.rst) => {
            (Class::Invalid, Update::None)
        }
        (_, Signal::Tcp(flags)) if flags.rst => (Class::Closing, Update::Close(id)),
        (
            Phase::Opening { .. },
            Signal::Tcp(TcpFlags {
                syn: true,
                ack: false,
                ..
            }),
        ) if forward => (Class::New, Update::Touch(id, phase)),
        (
            Phase::Opening { .. },
            Signal::Tcp(TcpFlags {
                syn: true,
                ack: true,
                ..
            }),
        ) if !forward => (
            Class::Established,
            Update::Touch(id, Phase::Opening { reply: true }),
        ),
        (
            Phase::Opening { reply: true },
            Signal::Tcp(TcpFlags {
                syn: false,
                ack: true,
                fin: false,
                ..
            }),
        ) if forward => (Class::Established, Update::Touch(id, Phase::Tcp)),
        (
            Phase::Tcp,
            Signal::Tcp(TcpFlags {
                syn: false,
                fin: false,
                ack: true,
                ..
            }),
        ) => (Class::Established, Update::Touch(id, phase)),
        (Phase::Tcp, Signal::Tcp(flags)) if flags.fin => {
            closing(alias, [false; 2], [false; 2], flags)
        }
        (Phase::Closing { fin, ack }, Signal::Tcp(flags))
            if !flags.syn && (flags.fin || flags.ack) =>
        {
            closing(alias, fin, ack, flags)
        }
        _ => (Class::Invalid, Update::None),
    }
}

fn closing(
    alias: Alias,
    mut fin: [bool; 2],
    mut ack: [bool; 2],
    flags: TcpFlags,
) -> (Class, Update) {
    let sender = usize::from(!alias.forward);
    fin[sender] |= flags.fin;
    ack[1 - sender] |= flags.ack && fin[1 - sender];
    if ack == [true; 2] {
        (Class::Closing, Update::Close(alias.id))
    } else {
        (
            Class::Closing,
            Update::Touch(alias.id, Phase::Closing { fin, ack }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stateful_policy_holds_the_per_device_limit_and_purges() {
        let mut project: Project =
            serde_json::from_str(include_str!("../../../fixtures/valid/private.json")).unwrap();
        let gateway = Id::new("gateway").unwrap();
        let port = Id::new("gateway-lan").unwrap();
        let device = project
            .devices
            .iter_mut()
            .find(|device| device.id == gateway)
            .unwrap();
        device.network.firewall = Some(Box::new(FirewallConfig {
            stateful: true,
            default_policy: Verdict::Accept,
            ..Default::default()
        }));
        private_profile(&mut project);
        project.validate().unwrap();
        let device = project.device(&gateway).unwrap();
        let mut context = Context {
            project: &project,
            wait_factor: WaitFactor::default(),
            now: 0,
            flow: Id::new("capacity-test").unwrap(),
            effects: Vec::new(),
            facts: Vec::new(),
        };
        let mut network = Network::default();
        for index in 0..=MAX_PER_DEVICE {
            let frame = network
                .frame(
                    device.interfaces[0].mac.clone(),
                    device.interfaces[0].mac.clone(),
                    Payload::Ipv4Transport {
                        source: Ipv4Addr::new(192, 168, 10, 2),
                        destination: Ipv4Addr::new(198, 51, 100, 10),
                        ttl: 64,
                        packet: TransportPacket::Udp {
                            source_port: 20000 + index as u16,
                            destination_port: 9000,
                            length: 8,
                            data_base64: String::new(),
                        },
                    },
                )
                .unwrap();
            assert_eq!(
                network
                    .filter_ingress(&mut context, device, &port, &frame)
                    .unwrap(),
                index < MAX_PER_DEVICE
            );
        }
        assert_eq!(network.tracked_connections(None).len(), MAX_PER_DEVICE);
        assert_eq!(network.conntrack.index.len(), 2 * MAX_PER_DEVICE);
        assert!(
            context
                .facts
                .iter()
                .any(|fact| fact.kind == "conntrack.verdict"
                    && fact.payload["classification"] == "conntrack.table_full")
        );
        network.conntrack.purge(&mut context, &gateway);
        assert!(network.tracked_connections(None).is_empty());
        assert!(network.conntrack.index.is_empty());
    }
}
