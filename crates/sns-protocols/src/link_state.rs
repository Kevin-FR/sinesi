//! Bounded, deterministic IPv4 link-state exercise over simulated Ethernet.
use super::{
    forwarding::Ipv4ControlDatagram,
    routing::{Origin, RouteView},
    *,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};

pub(super) const PORT: u16 = 5509;
pub(super) const MULTICAST: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 5);
const HELLO_US: u64 = 1_000_000;
const NEIGHBOR_US: u64 = 3_000_000;
const REFRESH_US: u64 = 4_000_000;
const LSA_US: u64 = 8_000_000;
const MAX_WIRE: usize = 16_384;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Adjacency {
    router: Id,
    cost: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Prefix {
    network: Ipv4Addr,
    length: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Advertisement {
    origin: Id,
    sequence: Decimal,
    expires_us: Decimal,
    links: Vec<Adjacency>,
    prefixes: Vec<Prefix>,
}

#[derive(Serialize, Deserialize)]
#[serde(
    tag = "message",
    content = "body",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum Message {
    Hello { router: Id },
    Topology(Advertisement),
}

#[derive(Clone, Serialize)]
struct Neighbor {
    address: Ipv4Addr,
    expires_us: u64,
}

#[derive(Clone, Default, Serialize)]
struct Router {
    neighbors: BTreeMap<(Id, Id), Neighbor>,
    database: BTreeMap<Id, Advertisement>,
    routes: BTreeMap<Prefix, RouteView>,
    sequence: u64,
}

#[derive(Clone, Default, Serialize)]
pub(super) struct State {
    routers: BTreeMap<Id, Router>,
}

impl State {
    pub(super) fn is_empty(&self) -> bool {
        self.routers.is_empty()
    }

    pub(super) fn routes(&self, device: &Id, now: u64) -> impl Iterator<Item = RouteView> + '_ {
        self.routers
            .get(device)
            .into_iter()
            .flat_map(|router| router.routes.values())
            .filter(move |route| route.expires_us.is_some_and(|expiry| expiry.0 > now))
            .cloned()
    }
}

fn ports(host: &Device) -> impl Iterator<Item = (&Interface, Ipv4Addr, u8)> {
    let mut ports: Vec<_> = host
        .interfaces
        .iter()
        .filter(|nic| nic.medium == Medium::Ethernet)
        .filter_map(|nic| ip(nic).map(|(address, prefix)| (nic, address, prefix)))
        .collect();
    ports.sort_by_key(|(nic, _, _)| &nic.id);
    ports.into_iter()
}

fn local_prefixes(host: &Device) -> BTreeSet<Prefix> {
    ports(host)
        .filter_map(|(_, address, length)| {
            subnet(address, length)
                .ok()
                .map(|(network, _)| Prefix { network, length })
        })
        .filter(|prefix| !prefix.network.is_loopback() && !prefix.network.is_multicast())
        .collect()
}

fn deadline(now: u64, duration: u64) -> Result<u64, Diagnostic> {
    now.checked_add(duration)
        .ok_or_else(|| Diagnostic::new("simulation.time_overflow", "link_state"))
}

impl Router {
    fn next_hops<'a>(
        &'a self,
        config: &'a LinkStateConfig,
        now: u64,
    ) -> BTreeMap<&'a Id, (u8, &'a Id, &'a Neighbor)> {
        let mut result = BTreeMap::new();
        for ((interface, router), neighbor) in &self.neighbors {
            if neighbor.expires_us <= now {
                continue;
            }
            let candidate = (config.interface_cost(interface), interface, neighbor);
            if result
                .get(router)
                .is_none_or(|(cost, port, _)| (candidate.0, candidate.1) < (*cost, *port))
            {
                result.insert(router, candidate);
            }
        }
        result
    }

    fn shortest_paths(&self, root: &Id, now: u64) -> BTreeMap<Id, (u16, Id, u64)> {
        let mut best = BTreeMap::new();
        let mut queue = BTreeSet::from([(0u16, root.clone(), root.clone())]);
        best.insert(root.clone(), (0, root.clone(), u64::MAX));
        while let Some((distance, first, router)) = queue.pop_first() {
            let current = &best[&router];
            if (distance, &first) != (current.0, &current.1) {
                continue;
            }
            let Some(advertisement) = self
                .database
                .get(&router)
                .filter(|advertisement| advertisement.expires_us.0 > now)
            else {
                continue;
            };
            let expiry = current.2.min(advertisement.expires_us.0);
            for link in &advertisement.links {
                let Some(peer) = self.database.get(&link.router).filter(|peer| {
                    peer.expires_us.0 > now && peer.links.iter().any(|edge| edge.router == router)
                }) else {
                    continue;
                };
                let distance = distance + u16::from(link.cost);
                let first = if &router == root {
                    &link.router
                } else {
                    &first
                };
                if best
                    .get(&link.router)
                    .is_none_or(|old| (distance, first) < (old.0, &old.1))
                {
                    best.insert(
                        link.router.clone(),
                        (distance, first.clone(), expiry.min(peer.expires_us.0)),
                    );
                    queue.insert((distance, first.clone(), link.router.clone()));
                }
            }
        }
        best.remove(root);
        best
    }

    fn update_routes(&mut self, c: &mut Context<'_>, host: &Device, config: &LinkStateConfig) {
        let locals = local_prefixes(host);
        let next_hops = self.next_hops(config, c.now);
        let mut chosen: BTreeMap<Prefix, (Id, RouteView)> = BTreeMap::new();
        for (router, (cost, first, expiry)) in self.shortest_paths(&host.id, c.now) {
            let Some((_, interface, neighbor)) = next_hops.get(&first) else {
                continue;
            };
            for prefix in &self.database[&router].prefixes {
                if locals.contains(prefix) {
                    continue;
                }
                if chosen.get(prefix).is_none_or(|(hop, route)| {
                    (cost, &first, Some(*interface)) < (route.metric, hop, route.interface.as_ref())
                }) {
                    chosen.insert(
                        prefix.clone(),
                        (
                            first.clone(),
                            RouteView {
                                network: prefix.network,
                                prefix: prefix.length,
                                gateway: Some(neighbor.address),
                                interface: Some((*interface).clone()),
                                origin: Origin::LinkState,
                                metric: cost,
                                expires_us: Some(Decimal(expiry.min(neighbor.expires_us))),
                            },
                        ),
                    );
                }
            }
        }
        let routes: BTreeMap<_, _> = chosen
            .into_iter()
            .map(|(prefix, (_, route))| (prefix, route))
            .collect();
        for (prefix, route) in &self.routes {
            if !routes.contains_key(prefix) {
                c.fact(
                    "link_state.route.withdrawn",
                    &host.id,
                    json!({"route":route}),
                );
            }
        }
        for (prefix, route) in &routes {
            if self.routes.get(prefix).is_none_or(|old| {
                (route.metric, &route.interface, &route.gateway)
                    != (old.metric, &old.interface, &old.gateway)
            }) {
                c.fact("link_state.route.changed", &host.id, json!({"route":route}));
            }
        }
        self.routes = routes;
    }
}

impl Network {
    pub(super) fn link_state_tick(
        &mut self,
        c: &mut Context<'_>,
        device: &Id,
    ) -> Result<(), Diagnostic> {
        let Some(host) = c.project.device(device) else {
            return Ok(());
        };
        let Some(config) = &host.network.link_state else {
            return Ok(());
        };
        let router = self
            .routing
            .link_state
            .routers
            .entry(device.clone())
            .or_default();
        let mut removed = false;
        router.neighbors.retain(|(interface, peer), neighbor| {
            if neighbor.expires_us > c.now {
                return true;
            }
            removed = true;
            c.fact(
                "link_state.neighbor.expired",
                device,
                json!({"neighbor":peer,"interface":interface,"address":neighbor.address}),
            );
            false
        });
        router.database.retain(|origin, lsa| {
            if lsa.expires_us.0 > c.now {
                return true;
            }
            c.fact(
                "link_state.advertisement.expired",
                device,
                json!({"origin":origin,"sequence":lsa.sequence}),
            );
            false
        });
        let refresh = router
            .database
            .get(device)
            .is_none_or(|own| own.expires_us.0.saturating_sub(c.now) <= LSA_US - REFRESH_US);
        self.link_state_send(
            c,
            host,
            &Message::Hello {
                router: device.clone(),
            },
            None,
        )?;
        if refresh || removed {
            self.link_state_publish(c, host, config)?;
        }
        self.routing
            .link_state
            .routers
            .get_mut(device)
            .unwrap()
            .update_routes(c, host, config);
        c.timer(
            HELLO_US,
            Action::LinkStateTick {
                device: device.clone(),
            },
        )
    }

    fn link_state_send(
        &mut self,
        c: &mut Context<'_>,
        host: &Device,
        message: &Message,
        except: Option<&Id>,
    ) -> Result<(), Diagnostic> {
        let bytes = serde_json::to_vec(message).expect("link-state data is serializable");
        let packet = TransportPacket::Udp {
            source_port: PORT,
            destination_port: PORT,
            length: (bytes.len() + 8) as u16,
            data_base64: STANDARD.encode(bytes),
        };
        for (nic, address, _) in ports(host).filter(|(port, _, _)| Some(&port.id) != except) {
            let payload = Payload::Ipv4Transport {
                source: address,
                destination: MULTICAST,
                ttl: 1,
                packet: packet.clone(),
            };
            let frame = self.frame(nic.mac.clone(), BROADCAST.into(), payload)?;
            self.send(c, &nic.id, frame);
        }
        Ok(())
    }

    fn link_state_publish(
        &mut self,
        c: &mut Context<'_>,
        host: &Device,
        config: &LinkStateConfig,
    ) -> Result<(), Diagnostic> {
        let router = self.routing.link_state.routers.get_mut(&host.id).unwrap();
        router.sequence = router
            .sequence
            .checked_add(1)
            .ok_or_else(|| Diagnostic::new("simulation.sequence_overflow", "link_state"))?;
        let advertisement = Advertisement {
            origin: host.id.clone(),
            sequence: Decimal(router.sequence),
            expires_us: Decimal(deadline(c.now, LSA_US)?),
            links: router
                .next_hops(config, c.now)
                .into_iter()
                .map(|(neighbor, (cost, _, _))| Adjacency {
                    router: neighbor.clone(),
                    cost,
                })
                .collect(),
            prefixes: local_prefixes(host).into_iter().collect(),
        };
        router
            .database
            .insert(host.id.clone(), advertisement.clone());
        c.fact(
            "link_state.advertisement.sent",
            &host.id,
            json!({"advertisement":advertisement}),
        );
        self.link_state_send(c, host, &Message::Topology(advertisement), None)
    }

    pub(super) fn link_state_receive(
        &mut self,
        c: &mut Context<'_>,
        host: &Device,
        interface: &Id,
        Ipv4ControlDatagram {
            source,
            ttl,
            length,
            data,
        }: Ipv4ControlDatagram<'_>,
    ) -> Result<(), Diagnostic> {
        let Some(config) = &host.network.link_state else {
            return Ok(());
        };
        let valid_source = ports(host).any(|(port, local, prefix)| {
            &port.id == interface
                && source != local
                && !source.is_unspecified()
                && !source.is_multicast()
                && !source.is_loopback()
                && subnet(local, prefix)
                    .ok()
                    .zip(subnet(source, prefix).ok())
                    .is_some_and(|((network, broadcast), (other, _))| {
                        network == other
                            && (prefix >= 31 || source != network && source != broadcast)
                    })
        });
        let message = (valid_source && ttl == 1 && data.len() <= MAX_WIRE)
            .then(|| STANDARD.decode(data).ok())
            .flatten()
            .filter(|bytes| bytes.len() + 8 == usize::from(length))
            .and_then(|bytes| serde_json::from_slice::<Message>(&bytes).ok());
        let Some(message) = message else {
            c.fact(
                "link_state.datagram.rejected",
                &host.id,
                json!({"interface":interface,"source":source}),
            );
            return Ok(());
        };
        let router = self
            .routing
            .link_state
            .routers
            .entry(host.id.clone())
            .or_default();
        match message {
            Message::Hello { router: peer } => {
                if peer == host.id
                    || !c.project.device(&peer).is_some_and(|origin| {
                        origin.network.link_state.is_some()
                            && ports(origin).any(|(_, address, _)| address == source)
                    })
                {
                    return Ok(());
                }
                let old = router.neighbors.insert(
                    (interface.clone(), peer.clone()),
                    Neighbor {
                        address: source,
                        expires_us: deadline(c.now, NEIGHBOR_US)?,
                    },
                );
                if old.is_none_or(|neighbor| {
                    neighbor.expires_us <= c.now || neighbor.address != source
                }) {
                    c.fact(
                        "link_state.neighbor.up",
                        &host.id,
                        json!({"interface":interface,"neighbor":peer,"address":source}),
                    );
                    self.link_state_publish(c, host, config)?;
                }
            }
            Message::Topology(advertisement) => {
                if advertisement.origin == host.id
                    || !router.neighbors.iter().any(|((port, _), neighbor)| {
                        port == interface
                            && neighbor.address == source
                            && neighbor.expires_us > c.now
                    })
                    || router
                        .database
                        .get(&advertisement.origin)
                        .is_some_and(|old| old.sequence.0 >= advertisement.sequence.0)
                {
                    return Ok(());
                }
                let valid_origin = c
                    .project
                    .device(&advertisement.origin)
                    .is_some_and(|origin| {
                        origin.network.link_state.is_some()
                            && advertisement
                                .prefixes
                                .iter()
                                .cloned()
                                .collect::<BTreeSet<_>>()
                                == local_prefixes(origin)
                    });
                let links = &advertisement.links;
                let valid_links = links.len() < MAX_LINK_STATE_ROUTERS
                    && links.windows(2).all(|pair| pair[0].router < pair[1].router)
                    && links.iter().all(|link| {
                        (1..=100).contains(&link.cost)
                            && link.router != advertisement.origin
                            && c.project
                                .device(&link.router)
                                .is_some_and(|peer| peer.network.link_state.is_some())
                    });
                if !valid_origin
                    || !valid_links
                    || advertisement.prefixes.len() > 32
                    || advertisement.sequence.0 == 0
                    || advertisement.expires_us.0 <= c.now
                    || advertisement.expires_us.0 > deadline(c.now, LSA_US)?
                {
                    c.fact(
                        "link_state.datagram.rejected",
                        &host.id,
                        json!({"interface":interface,"source":source}),
                    );
                    return Ok(());
                }
                router
                    .database
                    .insert(advertisement.origin.clone(), advertisement.clone());
                c.fact(
                    "link_state.advertisement.received",
                    &host.id,
                    json!({"interface":interface,"source":source,"advertisement":advertisement}),
                );
                self.link_state_send(c, host, &Message::Topology(advertisement), Some(interface))?;
            }
        }
        self.routing
            .link_state
            .routers
            .get_mut(&host.id)
            .unwrap()
            .update_routes(c, host, config);
        Ok(())
    }
}
