use super::*;

impl Network {
    pub(crate) fn autoconf_v6(
        &mut self,
        c: &mut Context<'_>,
        action: &Action,
    ) -> Result<(), Diagnostic> {
        match action {
            Action::Ipv6Start => {
                let mut ports = c
                    .project
                    .devices
                    .iter()
                    .flat_map(|device| {
                        device.interfaces.iter().filter_map(move |nic| {
                            nic.ipv6.as_ref().map(|config| (device, nic, config))
                        })
                    })
                    .collect::<Vec<_>>();
                ports.sort_by_key(|(_, nic, _)| &nic.id);
                for (device, nic, config) in ports {
                    if config.slaac {
                        let source = nic.ipv6_link_local().unwrap();
                        let frame = self.frame(
                            nic.mac.to_ascii_lowercase(),
                            ALL_ROUTERS_MAC.into(),
                            Payload::Ipv6 {
                                source,
                                destination: ALL_ROUTERS,
                                hop_limit: 255,
                                icmp: Icmpv6::RouterSolicitation,
                            },
                        )?;
                        c.fact(
                            "ndp.router_solicitation.sent",
                            &device.id,
                            json!({"interface":nic.id,"source":source}),
                        );
                        self.send(c, &nic.id, frame);
                    }
                    if config.advertise_prefix.is_some() {
                        self.advertise_v6(c, device, nic)?;
                        c.timer(
                            ROUTER_ADVERTISEMENT_US,
                            Action::Ipv6RouterAdvertise {
                                interface: nic.id.clone(),
                            },
                        )?;
                    }
                }
            }
            Action::Ipv6RouterAdvertise { interface } => {
                let device = c.project.device_for_interface(interface).unwrap();
                let nic = device
                    .interfaces
                    .iter()
                    .find(|nic| &nic.id == interface)
                    .unwrap();
                self.advertise_v6(c, device, nic)?;
                c.timer(ROUTER_ADVERTISEMENT_US, action.clone())?;
            }
            Action::Ipv6RouterExpire {
                interface,
                address,
                expires,
            } => {
                let Some(entries) = self.ipv6.routers.get_mut(interface) else {
                    return Ok(());
                };
                if entries.get(address) == Some(expires) {
                    entries.remove(address);
                    if entries.is_empty() {
                        self.ipv6.routers.remove(interface);
                    }
                    let device = c.project.device_for_interface(interface).unwrap();
                    c.fact(
                        "ndp.router.expired",
                        &device.id,
                        json!({"interface":interface,"router":address}),
                    );
                }
            }
            Action::Ipv6DadComplete {
                interface,
                address,
                expires,
            } => {
                let entry = self
                    .ipv6
                    .autoconf
                    .get_mut(interface)
                    .and_then(|entries| entries.get_mut(address));
                if let Some(entry @ Autoconf::Tentative(_)) = entry
                    && matches!(entry, Autoconf::Tentative(deadline) if *deadline == *expires)
                {
                    *entry = Autoconf::Preferred;
                    let device = c.project.device_for_interface(interface).unwrap();
                    c.fact(
                        "ipv6.slaac.configured",
                        &device.id,
                        json!({"interface":interface,"address":address,"prefix_length":64}),
                    );
                }
            }
            _ => unreachable!("non-IPv6 autoconfiguration timer"),
        }
        Ok(())
    }

    pub(super) fn advertise_v6(
        &mut self,
        c: &mut Context<'_>,
        device: &Device,
        nic: &Interface,
    ) -> Result<(), Diagnostic> {
        let prefix = nic.ipv6.as_ref().unwrap().advertise_prefix.unwrap();
        let source = nic.ipv6_link_local().unwrap();
        let frame = self.frame(
            nic.mac.to_ascii_lowercase(),
            ALL_NODES_MAC.into(),
            Payload::Ipv6 {
                source,
                destination: ALL_NODES,
                hop_limit: 255,
                icmp: Icmpv6::RouterAdvertisement { prefix },
            },
        )?;
        c.fact("ndp.router_advertisement.sent", &device.id,
            json!({"interface":nic.id,"source":source,"prefix":prefix,"prefix_length":64,"lifetime_us":Decimal(ROUTER_LIFETIME_US)}));
        self.send(c, &nic.id, frame);
        Ok(())
    }

    pub(super) fn receive_advertisement(
        &mut self,
        c: &mut Context<'_>,
        device: &Device,
        nic: &Interface,
        router: Ipv6Addr,
        prefix: Ipv6Addr,
    ) -> Result<(), Diagnostic> {
        let expires = c
            .now
            .checked_add(ROUTER_LIFETIME_US)
            .ok_or_else(|| Diagnostic::new("simulation.time_overflow", "ndp.router"))?;
        let routers = self.ipv6.routers.entry(nic.id.clone()).or_default();
        if routers.len() < MAX_LEARNED_ROUTERS || routers.contains_key(&router) {
            routers.insert(router, expires);
            c.fact("ndp.router_advertisement.received", &device.id,
                json!({"interface":nic.id,"router":router,"prefix":prefix,"prefix_length":64,"expires_us":Decimal(expires)}));
            c.timer(
                ROUTER_LIFETIME_US,
                Action::Ipv6RouterExpire {
                    interface: nic.id.clone(),
                    address: router,
                    expires,
                },
            )?;
        }
        let address = nic.ipv6_eui64_address(prefix).unwrap();
        if self.has_address_v6(nic, address) {
            return Ok(());
        }
        let entries = self.ipv6.autoconf.entry(nic.id.clone()).or_default();
        if entries.len() >= MAX_AUTOCONF_ADDRESSES || entries.contains_key(&address) {
            return Ok(());
        }
        let expires = c
            .now
            .checked_add(SOLICITATION_TIMEOUT_US)
            .ok_or_else(|| Diagnostic::new("simulation.time_overflow", "ipv6.dad"))?;
        entries.insert(address, Autoconf::Tentative(expires));
        let (destination, mac) = multicast(address);
        let frame = self.frame(
            nic.mac.to_ascii_lowercase(),
            mac,
            Payload::Ipv6 {
                source: Ipv6Addr::UNSPECIFIED,
                destination,
                hop_limit: 255,
                icmp: Icmpv6::DadSolicitation { target: address },
            },
        )?;
        c.fact(
            "ipv6.dad.started",
            &device.id,
            json!({"interface":nic.id,"address":address,"expires_us":Decimal(expires)}),
        );
        self.send(c, &nic.id, frame);
        c.timer(
            SOLICITATION_TIMEOUT_US,
            Action::Ipv6DadComplete {
                interface: nic.id.clone(),
                address,
                expires,
            },
        )
    }

    pub(super) fn dad_conflict(
        &mut self,
        c: &mut Context<'_>,
        device: &Device,
        nic: &Interface,
        address: Ipv6Addr,
    ) {
        let entry = self
            .ipv6
            .autoconf
            .get_mut(&nic.id)
            .and_then(|entries| entries.get_mut(&address));
        if let Some(entry @ Autoconf::Tentative(_)) = entry {
            *entry = Autoconf::Conflict;
            c.fact(
                "ipv6.dad.conflict",
                &device.id,
                json!({"interface":nic.id,"address":address}),
            );
        }
    }
}
