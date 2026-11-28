//! IPv6 forwarding, neighbor discovery and ICMPv6 echo.
use super::*;
use std::net::Ipv6Addr;
mod autoconf;

const SOLICITATION_TIMEOUT_US: u64 = 1_000_000;
const NEIGHBOR_RETENTION_US: u64 = 30_000_000;
const MAX_NEIGHBORS: usize = 65_536;
const IPV6_MULTICAST: u128 = 0xff02_0000_0000_0000_0000_0001_ff00_0000;
const ALL_NODES: Ipv6Addr = Ipv6Addr::from_bits(0xff02_u128 << 112 | 1);
const ALL_ROUTERS: Ipv6Addr = Ipv6Addr::from_bits(0xff02_u128 << 112 | 2);
const ALL_NODES_MAC: &str = "33:33:00:00:00:01";
const ALL_ROUTERS_MAC: &str = "33:33:00:00:00:02";
const ROUTER_ADVERTISEMENT_US: u64 = 10_000_000;
const ROUTER_LIFETIME_US: u64 = 30_000_000;
const MAX_AUTOCONF_ADDRESSES: usize = 4;
const MAX_LEARNED_ROUTERS: usize = 8;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Icmpv6 {
    NeighborSolicitation {
        target: Ipv6Addr,
        source_mac: String,
    },
    NeighborAdvertisement {
        target: Ipv6Addr,
        target_mac: String,
        solicited: bool,
        override_existing: bool,
    },
    EchoRequest {
        identifier: Id,
    },
    EchoReply {
        identifier: Id,
    },
    Error {
        icmp_type: u8,
        icmp_code: u8,
        identifier: Id,
        original_destination: Ipv6Addr,
    },
    RouterSolicitation,
    RouterAdvertisement {
        prefix: Ipv6Addr,
    },
    DadSolicitation {
        target: Ipv6Addr,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct Neighbor {
    pub mac: String,
    pub expires_us: Decimal,
}

#[derive(Clone, Debug, Serialize)]
pub struct Ipv6InterfaceView {
    pub autoconfigured: Vec<Ipv6Addr>,
    pub default_router: Option<Ipv6Addr>,
}

#[derive(Clone, Serialize)]
struct Waiting {
    token: Id,
    packets: Vec<(Id, Payload)>,
}

#[derive(Clone, Serialize)]
struct Probe {
    started_us: u64,
    interface: Id,
    destination: Ipv6Addr,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "snake_case")]
enum Autoconf {
    Tentative(u64),
    Preferred,
    Conflict,
}

#[derive(Clone, Default, Serialize)]
pub(super) struct State {
    cache: BTreeMap<(Id, Ipv6Addr), Neighbor>,
    waiting: BTreeMap<(Id, Ipv6Addr), Waiting>,
    probes: BTreeMap<Id, Probe>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    autoconf: BTreeMap<Id, BTreeMap<Ipv6Addr, Autoconf>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    routers: BTreeMap<Id, BTreeMap<Ipv6Addr, u64>>,
}

impl State {
    pub(super) fn is_empty(&self) -> bool {
        self.cache.is_empty()
            && self.waiting.is_empty()
            && self.probes.is_empty()
            && self.autoconf.is_empty()
            && self.routers.is_empty()
    }
}

fn multicast(address: Ipv6Addr) -> (Ipv6Addr, String) {
    let [.., a, b, c] = address.octets();
    (
        Ipv6Addr::from(
            IPV6_MULTICAST | (u128::from(a) << 16) | (u128::from(b) << 8) | u128::from(c),
        ),
        format!("33:33:ff:{a:02x}:{b:02x}:{c:02x}"),
    )
}

fn addresses(nic: &Interface) -> impl Iterator<Item = Ipv6Addr> + '_ {
    nic.ipv6_link_local().into_iter().chain(
        nic.ipv6
            .iter()
            .flat_map(|config| config.addresses.iter().map(|entry| entry.address)),
    )
}

fn ping_ports<'a>(
    project: &'a Project,
    source: &Id,
    interface: Option<&Id>,
    destination: Ipv6Addr,
) -> Result<(Vec<&'a Interface>, bool), Diagnostic> {
    if destination.is_unspecified() || destination.is_multicast() {
        return Err(Diagnostic::new("validation.reserved_ipv6", source.as_str()));
    }
    let device = project
        .device(source)
        .ok_or_else(|| Diagnostic::new("project.invalid_reference", source.as_str()))?;
    let ports: Vec<_> = device
        .interfaces
        .iter()
        .filter(|nic| nic.ipv6.is_some() && interface.is_none_or(|id| id == &nic.id))
        .collect();
    if ports.is_empty() {
        return Err(Diagnostic::new("ipv6.disabled", source.as_str()));
    }
    let local = destination == Ipv6Addr::LOCALHOST
        || ports
            .iter()
            .any(|nic| addresses(nic).any(|address| address == destination));
    if !local && destination.is_unicast_link_local() && ports.len() > 1 && interface.is_none() {
        return Err(Diagnostic::new("ipv6.interface_required", source.as_str()));
    }
    Ok((ports, local))
}

impl Network {
    fn configured_v6<'a>(
        &'a self,
        nic: &'a Interface,
    ) -> impl Iterator<Item = (u8, Ipv6Addr)> + 'a {
        nic.ipv6
            .iter()
            .flat_map(|config| {
                config
                    .addresses
                    .iter()
                    .map(|entry| (entry.prefix_length, entry.address))
            })
            .chain(
                self.ipv6
                    .autoconf
                    .get(&nic.id)
                    .into_iter()
                    .flat_map(|entries| {
                        entries.iter().filter_map(|(&address, entry)| {
                            matches!(entry, Autoconf::Preferred).then_some((64, address))
                        })
                    }),
            )
    }

    fn has_address_v6(&self, nic: &Interface, address: Ipv6Addr) -> bool {
        nic.ipv6_link_local() == Some(address)
            || self
                .configured_v6(nic)
                .any(|(_, configured)| configured == address)
    }

    fn on_link_v6(&self, nic: &Interface, destination: Ipv6Addr) -> Option<(u8, Ipv6Addr)> {
        if destination.is_unicast_link_local() {
            return nic.ipv6_link_local().map(|address| (64, address));
        }
        self.configured_v6(nic)
            .filter(|(prefix, address)| {
                ipv6_prefix(*address, *prefix) == ipv6_prefix(destination, *prefix)
            })
            .max_by_key(|(prefix, address)| (*prefix, std::cmp::Reverse(*address)))
    }

    fn source_v6(
        &self,
        device: &Device,
        nic: &Interface,
        destination: Ipv6Addr,
    ) -> Option<Ipv6Addr> {
        self.on_link_v6(nic, destination)
            .map(|(_, address)| address)
            .or_else(|| self.configured_v6(nic).map(|(_, address)| address).min())
            .or_else(|| {
                if device.kind != DeviceKind::Router {
                    return None;
                }
                device
                    .interfaces
                    .iter()
                    .flat_map(|nic| self.configured_v6(nic))
                    .map(|(_, address)| address)
                    .min()
            })
    }

    fn route_v6<'a>(
        &self,
        device: &Device,
        ports: &[&'a Interface],
        destination: Ipv6Addr,
        now: u64,
    ) -> Option<(&'a Interface, Ipv6Addr)> {
        let direct = ports.iter().filter_map(|nic| {
            self.on_link_v6(nic, destination)
                .map(|(prefix, _)| (prefix, 1, *nic, destination))
        });
        let configured = device.network.ipv6_routes.iter().filter_map(|route| {
            if destination.is_unicast_link_local()
                || ipv6_prefix(destination, route.prefix) != route.network
            {
                return None;
            }
            let nic = ports.iter().find(|nic| nic.id == route.interface)?;
            Some((route.prefix, 0, *nic, route.gateway.unwrap_or(destination)))
        });
        direct
            .chain(configured)
            .max_by_key(|(prefix, direct, nic, gateway)| {
                (*prefix, *direct, std::cmp::Reverse((&nic.id, *gateway)))
            })
            .map(|(_, _, nic, hop)| (nic, hop))
            .or_else(|| {
                let gateway = device.network.ipv6_gateway.as_ref()?;
                let nic = ports.iter().find(|nic| nic.id == gateway.interface)?;
                Some((*nic, gateway.address))
            })
            .or_else(|| {
                ports
                    .iter()
                    .filter_map(|nic| Some((*nic, self.learned_router(&nic.id, now)?)))
                    .min_by_key(|(nic, gateway)| (&nic.id, *gateway))
            })
    }

    pub fn neighbors(&self) -> &BTreeMap<(Id, Ipv6Addr), Neighbor> {
        &self.ipv6.cache
    }

    pub fn ipv6_interface_view(&self, interface: &Id, now: u64) -> Ipv6InterfaceView {
        let autoconfigured = self
            .ipv6
            .autoconf
            .get(interface)
            .into_iter()
            .flat_map(|entries| {
                entries.iter().filter_map(|(&address, entry)| {
                    matches!(entry, Autoconf::Preferred).then_some(address)
                })
            })
            .collect();
        Ipv6InterfaceView {
            autoconfigured,
            default_router: self.learned_router(interface, now),
        }
    }

    fn learned_router(&self, interface: &Id, now: u64) -> Option<Ipv6Addr> {
        self.ipv6
            .routers
            .get(interface)?
            .iter()
            .find_map(|(address, expiry)| (*expiry > now).then_some(*address))
    }

    pub fn validate_ping_v6(
        project: &Project,
        source: &Id,
        interface: Option<&Id>,
        destination: Ipv6Addr,
    ) -> Result<(), Diagnostic> {
        ping_ports(project, source, interface, destination).map(|_| ())
    }

    pub(super) fn ping_v6(
        &mut self,
        c: &mut Context<'_>,
        source: &Id,
        interface: Option<&Id>,
        destination: Ipv6Addr,
        hop_limit: u8,
    ) -> Result<(), Diagnostic> {
        let (ports, local) = ping_ports(c.project, source, interface, destination)?;
        let local = local
            || ports
                .iter()
                .any(|nic| self.has_address_v6(nic, destination));
        if local {
            c.fact(
                "icmpv6.echo.request",
                source,
                json!({"source":destination,"destination":destination,"hop_limit":hop_limit}),
            );
            c.fact("icmpv6.echo.reply", source, json!({"source":destination,"destination":destination,"rtt_us":"0","loopback":true}));
            return Ok(());
        }
        let device = c.project.device(source).expect("validated IPv6 source");
        let Some((nic, target, sender)) = self
            .route_v6(device, &ports, destination, c.now)
            .and_then(|(nic, target)| {
                Some((nic, target, self.source_v6(device, nic, destination)?))
            })
        else {
            c.fact("icmpv6.error", source, json!({"reason":"ipv6.no_route","destination":destination,"icmp_type":1,"icmp_code":0}));
            return Ok(());
        };
        if self.ipv6.probes.len() >= MAX_PENDING {
            return Err(Diagnostic::new("resource.limit_exceeded", "icmpv6"));
        }
        self.ipv6.probes.insert(
            c.flow.clone(),
            Probe {
                started_us: c.now,
                interface: nic.id.clone(),
                destination,
            },
        );
        c.fact("icmpv6.echo.request", source, json!({"source":sender,"destination":destination,"hop_limit":hop_limit,"interface":nic.id}));
        self.resolve_v6(
            c,
            nic,
            if target == destination {
                sender
            } else {
                nic.ipv6_link_local().unwrap()
            },
            target,
            Payload::Ipv6 {
                source: sender,
                destination,
                hop_limit,
                icmp: Icmpv6::EchoRequest {
                    identifier: c.flow.clone(),
                },
            },
        )?;
        c.timer(
            PING_TIMEOUT_US,
            Action::Ipv6PingTimeout {
                source: source.clone(),
            },
        )
    }

    fn resolve_v6(
        &mut self,
        c: &mut Context<'_>,
        nic: &Interface,
        source: Ipv6Addr,
        target: Ipv6Addr,
        packet: Payload,
    ) -> Result<(), Diagnostic> {
        let key = (nic.id.clone(), target);
        if let Some(neighbor) = self
            .ipv6
            .cache
            .get(&key)
            .filter(|entry| entry.expires_us.0 > c.now)
        {
            let frame = self.frame(nic.mac.to_ascii_lowercase(), neighbor.mac.clone(), packet)?;
            self.send(c, &nic.id, frame);
            return Ok(());
        }
        let packets = self
            .ipv6
            .waiting
            .values()
            .map(|value| value.packets.len())
            .sum::<usize>();
        if packets >= MAX_PENDING {
            return Err(Diagnostic::new("resource.limit_exceeded", "ndp_pending"));
        }
        if let Some(pending) = self.ipv6.waiting.get_mut(&key) {
            pending.packets.push((c.flow.clone(), packet));
            return Ok(());
        }
        let token = c.flow.clone();
        self.ipv6.waiting.insert(
            key,
            Waiting {
                token: token.clone(),
                packets: vec![(token.clone(), packet)],
            },
        );
        let (destination, group) = multicast(target);
        let mac = nic.mac.to_ascii_lowercase();
        let frame = self.frame(
            mac.clone(),
            group,
            Payload::Ipv6 {
                source,
                destination,
                hop_limit: 255,
                icmp: Icmpv6::NeighborSolicitation {
                    target,
                    source_mac: mac,
                },
            },
        )?;
        let device = &c.project.device_for_interface(&nic.id).unwrap().id;
        c.fact(
            "ndp.solicitation.sent",
            device,
            json!({"interface":nic.id,"target":target,"destination":destination}),
        );
        self.send(c, &nic.id, frame);
        c.timer(
            SOLICITATION_TIMEOUT_US,
            Action::NeighborTimeout {
                interface: nic.id.clone(),
                address: target,
                token,
            },
        )
    }

    fn learn_neighbor(
        &mut self,
        c: &mut Context<'_>,
        device: &Device,
        nic: &Interface,
        address: Ipv6Addr,
        mac: &str,
    ) -> Result<(), Diagnostic> {
        let expires = c
            .now
            .checked_add(NEIGHBOR_RETENTION_US)
            .ok_or_else(|| Diagnostic::new("simulation.time_overflow", "ndp"))?;
        let key = (nic.id.clone(), address);
        if self.ipv6.cache.len() >= MAX_NEIGHBORS && !self.ipv6.cache.contains_key(&key) {
            return Err(Diagnostic::new("resource.limit_exceeded", "ndp"));
        }
        self.ipv6.cache.insert(
            key.clone(),
            Neighbor {
                mac: mac.into(),
                expires_us: Decimal(expires),
            },
        );
        c.fact(
            "ndp.cache.learned",
            &device.id,
            json!({"interface":nic.id,"address":address,"mac":mac,"expires_us":Decimal(expires)}),
        );
        c.timer(
            NEIGHBOR_RETENTION_US,
            Action::NeighborExpire {
                interface: nic.id.clone(),
                address,
                expires,
            },
        )?;
        if let Some(waiting) = self.ipv6.waiting.remove(&key) {
            for (flow, packet) in waiting.packets {
                let previous = std::mem::replace(&mut c.flow, flow);
                let frame = self.frame(nic.mac.to_ascii_lowercase(), mac.into(), packet)?;
                self.send(c, &nic.id, frame);
                c.flow = previous;
            }
        }
        Ok(())
    }

    pub(super) fn neighbor_timer(&mut self, c: &mut Context<'_>, action: &Action) {
        match action {
            Action::NeighborExpire {
                interface,
                address,
                expires,
            } => {
                let key = (interface.clone(), *address);
                if self
                    .ipv6
                    .cache
                    .get(&key)
                    .is_some_and(|entry| entry.expires_us.0 == *expires)
                {
                    self.ipv6.cache.remove(&key);
                    let device = &c.project.device_for_interface(interface).unwrap().id;
                    c.fact(
                        "ndp.cache.expired",
                        device,
                        json!({"interface":interface,"address":address}),
                    );
                }
            }
            Action::NeighborTimeout {
                interface,
                address,
                token,
            } => {
                let key = (interface.clone(), *address);
                if self
                    .ipv6
                    .waiting
                    .get(&key)
                    .is_some_and(|waiting| &waiting.token == token)
                {
                    let device = &c.project.device_for_interface(interface).unwrap().id;
                    c.fact(
                        "ndp.timeout",
                        device,
                        json!({"interface":interface,"address":address}),
                    );
                    for (flow, _) in self.ipv6.waiting.remove(&key).unwrap().packets {
                        if c.project.schema_version >= J9_EXTENDED_PROJECT_VERSION
                            && !self.ipv6.probes.get(&flow).is_some_and(|probe| {
                                c.project
                                    .device_for_interface(&probe.interface)
                                    .is_some_and(|owner| &owner.id == device)
                            })
                        {
                            continue;
                        }
                        let previous = std::mem::replace(&mut c.flow, flow);
                        self.ipv6.probes.remove(&c.flow);
                        c.fact("icmpv6.error", device, json!({"reason":"ndp.timeout","destination":address,"icmp_type":1,"icmp_code":3}));
                        c.flow = previous;
                    }
                }
            }
            Action::Ipv6PingTimeout { source } => {
                if let Some(probe) = self.ipv6.probes.remove(&c.flow) {
                    c.fact(
                        "icmpv6.echo.timeout",
                        source,
                        json!({"destination":probe.destination,"reason":"icmpv6.echo.timeout"}),
                    );
                }
            }
            Action::PurgeNeighbors { device } => {
                self.ipv6.cache.retain(|(interface, _), _| {
                    c.project
                        .device_for_interface(interface)
                        .is_none_or(|owner| &owner.id != device)
                });
                c.fact("ndp.cache.cleared", device, json!({}));
            }
            _ => unreachable!("non-IPv6 timer"),
        }
    }

    pub(super) fn receive_v6(
        &mut self,
        c: &mut Context<'_>,
        device: &Device,
        nic: &Interface,
        frame: &Frame,
    ) -> Result<(), Diagnostic> {
        let Payload::Ipv6 {
            source,
            destination,
            hop_limit,
            icmp,
        } = &frame.payload
        else {
            unreachable!("IPv6 handler must receive an IPv6 frame")
        };
        if nic.ipv6.is_none() {
            c.fact(
                "ipv6.dropped",
                &device.id,
                json!({"reason":"ipv6.disabled","interface":nic.id,"frame":frame}),
            );
            return Ok(());
        }
        let solicited_group = if let Icmpv6::NeighborSolicitation { target, .. }
        | Icmpv6::DadSolicitation { target } = icmp
        {
            let matches_group = |address| {
                let (group, mac) = multicast(address);
                group == *destination && mac == frame.destination_mac
            };
            nic.ipv6_link_local().is_some_and(matches_group)
                || self
                    .configured_v6(nic)
                    .any(|(_, address)| matches_group(address))
                || self.ipv6.autoconf.get(&nic.id).is_some_and(|entries| {
                    matches!(entries.get(target), Some(Autoconf::Tentative(_)))
                        && matches_group(*target)
                })
        } else {
            false
        };
        let is_control_multicast = (*destination == ALL_NODES
            && frame.destination_mac == ALL_NODES_MAC
            && matches!(
                icmp,
                Icmpv6::RouterAdvertisement { .. }
                    | Icmpv6::NeighborAdvertisement {
                        solicited: false,
                        ..
                    }
            ))
            || (*destination == ALL_ROUTERS
                && frame.destination_mac == ALL_ROUTERS_MAC
                && nic
                    .ipv6
                    .as_ref()
                    .is_some_and(|config| config.advertise_prefix.is_some())
                && matches!(icmp, Icmpv6::RouterSolicitation));
        if !solicited_group
            && !is_control_multicast
            && !frame.destination_mac.eq_ignore_ascii_case(&nic.mac)
        {
            c.fact(
                "ethernet.filtered",
                &device.id,
                json!({"reason":"ipv6.other_destination","interface":nic.id,"frame":frame}),
            );
            return Ok(());
        }
        if *hop_limit == 0 {
            c.fact(
                "ipv6.dropped",
                &device.id,
                json!({"reason":"ipv6.hop_limit","interface":nic.id,"frame":frame}),
            );
            return Ok(());
        }
        if matches!(
            icmp,
            Icmpv6::EchoRequest { .. } | Icmpv6::EchoReply { .. } | Icmpv6::Error { .. }
        ) && !self.has_address_v6(nic, *destination)
        {
            let router_local = !destination.is_unicast_link_local()
                && device.kind == DeviceKind::Router
                && device
                    .interfaces
                    .iter()
                    .any(|port| self.has_address_v6(port, *destination));
            if !router_local {
                return self.forward_v6(c, device, nic, frame);
            }
        }
        match icmp {
            Icmpv6::NeighborSolicitation { target, source_mac } => {
                if *hop_limit != 255
                    || !solicited_group
                    || !source_mac.eq_ignore_ascii_case(&frame.source_mac)
                    || !self.has_address_v6(nic, *target)
                {
                    return Ok(());
                }
                c.fact(
                    "ndp.solicitation.received",
                    &device.id,
                    json!({"interface":nic.id,"source":source,"target":target}),
                );
                self.learn_neighbor(c, device, nic, *source, source_mac)?;
                let mac = nic.mac.to_ascii_lowercase();
                let advertisement = self.frame(
                    mac.clone(),
                    source_mac.clone(),
                    Payload::Ipv6 {
                        source: *target,
                        destination: *source,
                        hop_limit: 255,
                        icmp: Icmpv6::NeighborAdvertisement {
                            target: *target,
                            target_mac: mac,
                            solicited: true,
                            override_existing: true,
                        },
                    },
                )?;
                c.fact(
                    "ndp.advertisement.sent",
                    &device.id,
                    json!({"interface":nic.id,"target":target,"destination":source}),
                );
                self.send(c, &nic.id, advertisement);
            }
            Icmpv6::NeighborAdvertisement {
                target,
                target_mac,
                solicited,
                override_existing,
            } => {
                if !solicited
                    && *hop_limit == 255
                    && source == target
                    && is_control_multicast
                    && target_mac.eq_ignore_ascii_case(&frame.source_mac)
                {
                    self.dad_conflict(c, device, nic, *target);
                    return Ok(());
                }
                let valid = *hop_limit == 255
                    && source == target
                    && target_mac.eq_ignore_ascii_case(&frame.source_mac)
                    && self.has_address_v6(nic, *destination)
                    && *solicited
                    && *override_existing
                    && self.ipv6.waiting.contains_key(&(nic.id.clone(), *target));
                if !valid {
                    return Ok(());
                }
                c.fact(
                    "ndp.advertisement.received",
                    &device.id,
                    json!({"interface":nic.id,"address":target}),
                );
                self.learn_neighbor(c, device, nic, *target, target_mac)?;
            }
            Icmpv6::EchoRequest { identifier } => {
                let reply = Payload::Ipv6 {
                    source: *destination,
                    destination: *source,
                    hop_limit: 64,
                    icmp: Icmpv6::EchoReply {
                        identifier: identifier.clone(),
                    },
                };
                c.fact(
                    "icmpv6.echo.responded",
                    &device.id,
                    json!({"interface":nic.id,"source":destination,"destination":source}),
                );
                if c.project.schema_version < J9_EXTENDED_PROJECT_VERSION
                    || source.is_unicast_link_local()
                {
                    let reply = self.frame(
                        nic.mac.to_ascii_lowercase(),
                        frame.source_mac.clone(),
                        reply,
                    )?;
                    self.send(c, &nic.id, reply);
                } else {
                    self.send_routed_v6(c, device, *source, reply)?;
                }
            }
            Icmpv6::EchoReply { identifier }
                if self.ipv6.probes.get(identifier).is_some_and(|probe| {
                    (probe.interface == nic.id
                        || c.project.schema_version >= J9_EXTENDED_PROJECT_VERSION
                            && !destination.is_unicast_link_local())
                        && probe.destination == *source
                }) =>
            {
                let probe = self.ipv6.probes.remove(identifier).unwrap();
                c.fact(
                    "icmpv6.echo.reply",
                    &device.id,
                    json!({
                        "interface":nic.id,
                        "source":source,
                        "destination":destination,
                        "rtt_us":Decimal(c.now - probe.started_us)
                    }),
                );
            }
            Icmpv6::Error {
                icmp_type,
                icmp_code,
                identifier,
                original_destination,
            } if self
                .ipv6
                .probes
                .get(identifier)
                .is_some_and(|probe| probe.destination == *original_destination) =>
            {
                self.ipv6.probes.remove(identifier);
                c.fact(
                    "icmpv6.error",
                    &device.id,
                    json!({
                        "reason": if *icmp_type == 3 { "ipv6.hop_limit" } else { "ipv6.no_route" },
                        "source":source,"destination":original_destination,
                        "icmp_type":icmp_type,"icmp_code":icmp_code
                    }),
                );
            }
            Icmpv6::RouterSolicitation
                if *hop_limit == 255 && is_control_multicast && source.is_unicast_link_local() =>
            {
                self.advertise_v6(c, device, nic)?
            }
            Icmpv6::RouterAdvertisement { prefix }
                if *hop_limit == 255
                    && is_control_multicast
                    && source.is_unicast_link_local()
                    && nic.ipv6.as_ref().is_some_and(|config| config.slaac) =>
            {
                self.receive_advertisement(c, device, nic, *source, *prefix)?;
            }
            Icmpv6::DadSolicitation { target }
                if *hop_limit == 255 && solicited_group && source.is_unspecified() =>
            {
                if self.has_address_v6(nic, *target) {
                    let mac = nic.mac.to_ascii_lowercase();
                    let reply = self.frame(
                        mac.clone(),
                        ALL_NODES_MAC.into(),
                        Payload::Ipv6 {
                            source: *target,
                            destination: ALL_NODES,
                            hop_limit: 255,
                            icmp: Icmpv6::NeighborAdvertisement {
                                target: *target,
                                target_mac: mac,
                                solicited: false,
                                override_existing: false,
                            },
                        },
                    )?;
                    self.send(c, &nic.id, reply);
                } else {
                    self.dad_conflict(c, device, nic, *target);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn send_routed_v6(
        &mut self,
        c: &mut Context<'_>,
        device: &Device,
        destination: Ipv6Addr,
        packet: Payload,
    ) -> Result<(), Diagnostic> {
        let ports = device
            .interfaces
            .iter()
            .filter(|nic| nic.ipv6.is_some())
            .collect::<Vec<_>>();
        if let Some((nic, hop)) = self.route_v6(device, &ports, destination, c.now) {
            self.resolve_v6(c, nic, nic.ipv6_link_local().unwrap(), hop, packet)?;
        }
        Ok(())
    }

    fn forward_v6(
        &mut self,
        c: &mut Context<'_>,
        device: &Device,
        ingress: &Interface,
        frame: &Frame,
    ) -> Result<(), Diagnostic> {
        let Payload::Ipv6 {
            source,
            destination,
            hop_limit,
            icmp,
        } = &frame.payload
        else {
            unreachable!("IPv6 forwarding receives IPv6");
        };
        if !device.network.ipv6_forwarding
            || source.is_unicast_link_local()
            || destination.is_unicast_link_local()
            || source.is_unspecified()
            || destination.is_multicast()
        {
            return Ok(());
        }
        let ports = device
            .interfaces
            .iter()
            .filter(|nic| nic.ipv6.is_some())
            .collect::<Vec<_>>();
        let route = self.route_v6(device, &ports, *destination, c.now);
        if *hop_limit > 1
            && let Some((nic, hop)) = route
        {
            let hop_limit = *hop_limit - 1;
            c.fact(
                "ipv6.forwarded",
                &device.id,
                json!({
                    "source":source,"destination":destination,"ingress":ingress.id,
                    "interface":nic.id,"next_hop":hop,"hop_limit":hop_limit
                }),
            );
            return self.resolve_v6(
                c,
                nic,
                nic.ipv6_link_local().unwrap(),
                hop,
                Payload::Ipv6 {
                    source: *source,
                    destination: *destination,
                    hop_limit,
                    icmp: icmp.clone(),
                },
            );
        }
        let (icmp_type, reason) = if *hop_limit <= 1 {
            (3, "ipv6.hop_limit")
        } else {
            (1, "ipv6.no_route")
        };
        c.fact(
            "ipv6.dropped",
            &device.id,
            json!({"reason":reason,"interface":ingress.id,"frame":frame}),
        );
        if let Icmpv6::EchoRequest { identifier } | Icmpv6::EchoReply { identifier } = icmp
            && let Some((nic, hop)) = self.route_v6(device, &ports, *source, c.now)
            && let Some(sender) = self.source_v6(device, nic, *source)
        {
            let packet = Payload::Ipv6 {
                source: sender,
                destination: *source,
                hop_limit: 64,
                icmp: Icmpv6::Error {
                    icmp_type,
                    icmp_code: 0,
                    identifier: identifier.clone(),
                    original_destination: *destination,
                },
            };
            self.resolve_v6(c, nic, nic.ipv6_link_local().unwrap(), hop, packet)?;
        }
        Ok(())
    }
}
