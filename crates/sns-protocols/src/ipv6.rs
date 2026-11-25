//! Link-local IPv6 delivery, neighbor discovery and ICMPv6 echo.
use super::*;
use std::net::Ipv6Addr;

const SOLICITATION_TIMEOUT_US: u64 = 1_000_000;
const NEIGHBOR_RETENTION_US: u64 = 30_000_000;
const MAX_NEIGHBORS: usize = 65_536;
const IPV6_MULTICAST: u128 = 0xff02_0000_0000_0000_0000_0001_ff00_0000;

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
}

#[derive(Clone, Debug, Serialize)]
pub struct Neighbor {
    pub mac: String,
    pub expires_us: Decimal,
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

#[derive(Clone, Default, Serialize)]
pub(super) struct State {
    cache: BTreeMap<(Id, Ipv6Addr), Neighbor>,
    waiting: BTreeMap<(Id, Ipv6Addr), Waiting>,
    probes: BTreeMap<Id, Probe>,
}

impl State {
    pub(super) fn is_empty(&self) -> bool {
        self.cache.is_empty() && self.waiting.is_empty() && self.probes.is_empty()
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

fn source_address(nic: &Interface, destination: Ipv6Addr) -> Option<(u8, Ipv6Addr)> {
    if destination.is_unicast_link_local() {
        return nic.ipv6_link_local().map(|address| (64, address));
    }
    nic.ipv6
        .as_ref()?
        .addresses
        .iter()
        .filter(|entry| {
            let shift = 128 - entry.prefix_length;
            u128::from(entry.address) >> shift == u128::from(destination) >> shift
        })
        .map(|entry| (entry.prefix_length, entry.address))
        .max_by_key(|(prefix, address)| (*prefix, std::cmp::Reverse(*address)))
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
    pub fn neighbors(&self) -> &BTreeMap<(Id, Ipv6Addr), Neighbor> {
        &self.ipv6.cache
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
        if local {
            c.fact(
                "icmpv6.echo.request",
                source,
                json!({"source":destination,"destination":destination,"hop_limit":hop_limit}),
            );
            c.fact("icmpv6.echo.reply", source, json!({"source":destination,"destination":destination,"rtt_us":"0","loopback":true}));
            return Ok(());
        }
        let Some((_, sender, nic)) = ports
            .into_iter()
            .filter_map(|nic| source_address(nic, destination).map(|(len, a)| (len, a, nic)))
            .max_by_key(|(len, _, nic)| (*len, std::cmp::Reverse(&nic.id)))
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
            sender,
            destination,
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
        let solicited_group = matches!(icmp, Icmpv6::NeighborSolicitation { .. })
            && addresses(nic).any(|address| {
                let (group, mac) = multicast(address);
                group == *destination && mac == frame.destination_mac
            });
        if !solicited_group && !frame.destination_mac.eq_ignore_ascii_case(&nic.mac) {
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
        match icmp {
            Icmpv6::NeighborSolicitation { target, source_mac } => {
                if *hop_limit != 255
                    || !solicited_group
                    || !source_mac.eq_ignore_ascii_case(&frame.source_mac)
                    || !addresses(nic).any(|address| address == *target)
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
                let valid = *hop_limit == 255
                    && source == target
                    && target_mac.eq_ignore_ascii_case(&frame.source_mac)
                    && addresses(nic).any(|address| address == *destination)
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
                if addresses(nic).any(|address| address == *destination) {
                    let reply = self.frame(
                        nic.mac.to_ascii_lowercase(),
                        frame.source_mac.clone(),
                        Payload::Ipv6 {
                            source: *destination,
                            destination: *source,
                            hop_limit: 64,
                            icmp: Icmpv6::EchoReply {
                                identifier: identifier.clone(),
                            },
                        },
                    )?;
                    c.fact(
                        "icmpv6.echo.responded",
                        &device.id,
                        json!({"interface":nic.id,"source":destination,"destination":source}),
                    );
                    self.send(c, &nic.id, reply);
                }
            }
            Icmpv6::EchoReply { identifier } => {
                if addresses(nic).any(|address| address == *destination)
                    && self.ipv6.probes.get(identifier).is_some_and(|probe| {
                        probe.interface == nic.id && probe.destination == *source
                    })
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
            }
        }
        Ok(())
    }
}
