//! Single engine owner. Wall time only determines requested virtual bounds.
use sns_engine::{Engine, Limits, TraceEvent};
use sns_model::*;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
use std::{
    sync::{Arc, OnceLock, mpsc},
    time::Duration,
};
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

#[derive(Clone)]
pub(super) struct VlanSatRow {
    pub device: Id,
    pub vlan: u16,
    pub mac: String,
    pub interface: Id,
    pub expires: Decimal,
}
#[derive(Clone)]
pub struct Snapshot {
    pub wait_factor: WaitFactor,
    #[cfg(not(target_arch = "wasm32"))]
    pub bridges: std::collections::BTreeMap<Id, BridgeView>,
    pub epoch: u64,
    pub generation: u64,
    pub seed: u64,
    pub link_conditions: std::collections::BTreeMap<Id, LinkConditions>,
    pub command_serial: u64,
    pub revision: u64,
    pub project: Arc<Project>,
    pub effective: Arc<Project>,
    pub hosts: Arc<Vec<sns_apps::HostView>>,
    pub sockets: Vec<SocketView>,
    pub nat: Vec<sns_protocols::nat::Mapping>,
    pub firewall: std::collections::BTreeMap<Id, Vec<sns_protocols::firewall::Decision>>,
    pub tracked_connections: Arc<Vec<sns_protocols::ConnectionView>>,
    pub routes: std::collections::BTreeMap<Id, Vec<sns_protocols::routing::RouteView>>,
    pub rip_muted: std::collections::BTreeSet<Id>,
    pub trace: Arc<Vec<TraceEvent>>,
    pub(super) classroom_keys: Arc<std::collections::BTreeMap<(Id, Id), u16>>,
    pub now: u64,
    pub pending: usize,
    pub running: bool,
    pub tables: String,
    pub(super) vlan_sat: Vec<VlanSatRow>,
    pub neighbors: std::collections::BTreeMap<(Id, std::net::Ipv6Addr), sns_protocols::Neighbor>,
    pub(super) ipv6_interfaces: std::collections::BTreeMap<Id, sns_protocols::Ipv6InterfaceView>,
    pub(super) stp: Arc<Vec<sns_protocols::StpPortView>>,
    pub error: Option<String>,
    pub run_id: Id,
}
pub enum Job {
    Start {
        project: Project,
        epoch: u64,
        wait_factor: WaitFactor,
    },
    Stop,
    #[cfg(not(target_arch = "wasm32"))]
    BridgeStart {
        device: Id,
        config: ModemConfig,
    },
    #[cfg(not(target_arch = "wasm32"))]
    BridgeStop {
        device: Id,
    },
    Step,
    Running(bool),
    Speed(u32),
    Command(Command),
    Capture {
        checkpoint: bool,
        reply: mpsc::SyncSender<Result<Vec<u8>, String>>,
    },
    #[cfg(not(target_arch = "wasm32"))]
    Fence(mpsc::SyncSender<Snapshot>),
}
struct Owner {
    engine: Engine,
    #[cfg(not(target_arch = "wasm32"))]
    bridges: sns_bridge::Driver,
    epoch: u64,
    running: bool,
    speed: u32,
    serial: u64,
    command_identity: u64,
    horizon: u64,
    wall: Instant,
    last_error: Option<String>,
}

impl Owner {
    fn new(engine: Engine) -> Self {
        Self {
            engine,
            #[cfg(not(target_arch = "wasm32"))]
            bridges: Default::default(),
            epoch: 0,
            running: false,
            speed: 1,
            serial: 0,
            command_identity: 0,
            horizon: 0,
            wall: Instant::now(),
            last_error: None,
        }
    }

    fn bridge_active(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.bridges.active()
        }
        #[cfg(target_arch = "wasm32")]
        {
            false
        }
    }

    fn stop_bridges(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.bridges.stop_all(&mut self.engine);
    }

    fn view(&self) -> Snapshot {
        #[cfg(not(target_arch = "wasm32"))]
        let bridges = self.bridges.views();
        #[cfg(target_arch = "wasm32")]
        let bridges = Default::default();
        snapshot(
            &self.engine,
            self.running,
            self.last_error.clone(),
            self.epoch,
            self.serial,
            bridges,
        )
    }

    fn command(&mut self, job: Job) -> Result<(), Diagnostic> {
        match job {
            Job::Start {
                project,
                epoch,
                wait_factor,
            } => {
                self.stop_bridges();
                self.engine
                    .replace_project_with_wait_factor(project, wait_factor)?;
                #[cfg(not(target_arch = "wasm32"))]
                {
                    self.bridges = sns_bridge::Driver::default();
                }
                self.epoch = epoch;
                self.running = false;
                self.horizon = 0;
            }
            #[cfg(not(target_arch = "wasm32"))]
            Job::BridgeStart { device, config } => {
                self.bridges.start(&mut self.engine, &device, config)?
            }
            #[cfg(not(target_arch = "wasm32"))]
            Job::BridgeStop { device } => self.bridges.stop(&mut self.engine, &device),
            Job::Stop => {
                self.stop_bridges();
                self.running = false;
                self.engine.stop()?;
            }
            Job::Step => {
                self.running = false;
                self.engine.step()?;
                self.horizon = self.engine.now();
            }
            Job::Running(value) => {
                self.running = value;
                self.horizon = self.engine.now();
            }
            Job::Speed(value) => self.speed = value.clamp(1, 100),
            Job::Command(command) => {
                self.serial += 1;
                send(&mut self.engine, &mut self.command_identity, command)?;
            }
            Job::Capture { checkpoint, reply } => {
                self.running = false;
                self.horizon = self.engine.now();
                let serialize = |error: serde_json::Error| error.to_string();
                let result = if checkpoint {
                    self.engine
                        .checkpoint()
                        .map_err(|d| d.to_string())
                        .and_then(|p| serde_json::to_vec(&p).map_err(serialize))
                } else {
                    self.engine
                        .recording()
                        .map_err(|d| d.to_string())
                        .and_then(|r| serde_json::to_vec(&r).map_err(serialize))
                };
                let _ = reply.send(result);
            }
            #[cfg(not(target_arch = "wasm32"))]
            Job::Fence(reply) => {
                let _ = reply.send(self.view());
            }
        }
        self.wall = Instant::now();
        Ok(())
    }

    fn advance(&mut self) -> Result<bool, Diagnostic> {
        if !self.running {
            return Ok(false);
        }
        let elapsed = self.wall.elapsed().as_micros().min(100_000) as u64;
        self.wall = Instant::now();
        self.horizon = self
            .horizon
            .saturating_add(elapsed.saturating_mul(u64::from(self.speed)));
        let (processed, _) = self.engine.pump(128, Some(self.horizon))?;
        if self.engine.pending() == 0 && !self.bridge_active() {
            self.running = false;
            return Ok(true);
        }
        Ok(processed > 0)
    }

    fn tick(&mut self, job: Option<Job>) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        let fence = matches!(&job, Some(Job::Fence(_)));
        #[cfg(target_arch = "wasm32")]
        let fence = false;
        let result = if let Some(job) = job {
            self.command(job).map(|()| true)
        } else {
            self.advance()
        };
        #[cfg(not(target_arch = "wasm32"))]
        let bridged = self.bridges.poll(&mut self.engine);
        #[cfg(target_arch = "wasm32")]
        let bridged = false;
        match result {
            Err(error) => {
                self.running = false;
                self.last_error = Some(error.to_string());
                true
            }
            Ok(changed) => {
                if (changed || bridged) && !fence {
                    self.last_error = None;
                }
                changed || bridged
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
struct Cooperative {
    owner: Owner,
    jobs: mpsc::Receiver<Job>,
}

pub struct Worker {
    pub epoch: u64,
    submitted: u64,
    sender: mpsc::SyncSender<Job>,
    #[cfg(not(target_arch = "wasm32"))]
    receiver: mpsc::Receiver<Snapshot>,
    #[cfg(target_arch = "wasm32")]
    cooperative: Cooperative,
    pub view: Snapshot,
    wake: Arc<OnceLock<egui::Context>>,
}

impl Worker {
    pub fn new(project: Project, wait_factor: WaitFactor) -> Result<Self, String> {
        let engine =
            Engine::from_project_with_wait_factor(project, 42, Limits::default(), wait_factor)
                .map_err(|error| error.to_string())?;
        Self::from_engine(engine)
    }

    pub(super) fn from_engine(engine: Engine) -> Result<Self, String> {
        let owner = Owner::new(engine);
        let view = owner.view();
        let (sender, jobs) = mpsc::sync_channel(16);
        let wake = Arc::new(OnceLock::<egui::Context>::new());
        #[cfg(not(target_arch = "wasm32"))]
        let receiver = start_native(owner, jobs, wake.clone())?;
        Ok(Self {
            epoch: 0,
            submitted: 0,
            sender,
            #[cfg(not(target_arch = "wasm32"))]
            receiver,
            #[cfg(target_arch = "wasm32")]
            cooperative: Cooperative { owner, jobs },
            view,
            wake,
        })
    }
    pub(super) fn capture(
        &self,
        checkpoint: bool,
        reply: mpsc::SyncSender<Result<Vec<u8>, String>>,
    ) -> Result<(), String> {
        self.sender
            .try_send(Job::Capture { checkpoint, reply })
            .map_err(|_| "command.queue_full".into())
    }
    pub fn restart(&mut self, project: Project, wait_factor: WaitFactor) {
        let epoch = self.epoch + 1;
        match self.sender.try_send(Job::Start {
            project,
            epoch,
            wait_factor,
        }) {
            Ok(()) => self.epoch = epoch,
            Err(e) => self.view.error = Some(format!("command.queue_full:{e}")),
        }
    }
    pub fn pending_commands(&self) -> bool {
        !self.current() || self.submitted > self.view.command_serial
    }
    pub fn current(&self) -> bool {
        self.epoch == self.view.epoch
    }
    pub fn attach_context(&self, context: &egui::Context) {
        let _ = self.wake.set(context.clone());
    }
    pub fn submit(&mut self, job: Job) {
        let command = matches!(&job, Job::Command(_));
        match self.sender.try_send(job) {
            Ok(()) => {
                self.submitted += u64::from(command);
            }
            Err(e) => self.view.error = Some(format!("command.queue_full:{e}")),
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn poll(&mut self) {
        while let Ok(view) = self.receiver.try_recv() {
            self.view = view;
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn poll(&mut self) {
        let mut changed = false;
        // A render may service at most one user command and one bounded engine batch.
        let runtime = &mut self.cooperative;
        if let Ok(job) = runtime.jobs.try_recv() {
            changed = runtime.owner.tick(Some(job));
        }
        changed |= runtime.owner.tick(None);
        if changed {
            self.view = runtime.owner.view();
        }
        if let Some(context) = self.wake.get()
            && (runtime.owner.running || changed)
        {
            context.request_repaint_after(Duration::from_millis(16));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn wait(&mut self) -> Result<(), String> {
        // Tests fence the worker; the GUI never blocks on this method.
        let (reply, result) = mpsc::sync_channel(1);
        self.sender
            .send(Job::Fence(reply))
            .map_err(|e| e.to_string())?;
        self.view = result
            .recv_timeout(Duration::from_secs(10))
            .map_err(|e| e.to_string())?;
        while self.receiver.try_recv().is_ok() {}
        Ok(())
    }

    #[cfg(target_arch = "wasm32")]
    pub fn wait(&mut self) -> Result<(), String> {
        self.poll();
        if self.pending_commands() {
            return Err("state.pending_commands".into());
        }
        Ok(())
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn start_native(
    mut owner: Owner,
    jobs: mpsc::Receiver<Job>,
    wake: Arc<OnceLock<egui::Context>>,
) -> Result<mpsc::Receiver<Snapshot>, String> {
    // One replaceable projection in transit. A slow GUI never grows the queue.
    let (updates, receiver) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("sinesi-lan".into())
        .spawn(move || {
            let mut unpublished = None;
            loop {
                if let Some(view) = unpublished.take() {
                    match updates.try_send(view) {
                        Ok(()) => {
                            if let Some(context) = wake.get() {
                                context.request_repaint();
                            }
                        }
                        Err(mpsc::TrySendError::Full(view)) => unpublished = Some(view),
                        Err(mpsc::TrySendError::Disconnected(_)) => break,
                    }
                }
                let job = if owner.running || unpublished.is_some() || owner.bridge_active() {
                    match jobs.recv_timeout(Duration::from_millis(20)) {
                        Ok(job) => Some(job),
                        Err(mpsc::RecvTimeoutError::Timeout) => None,
                        Err(_) => break,
                    }
                } else {
                    match jobs.recv() {
                        Ok(job) => Some(job),
                        Err(_) => break,
                    }
                };
                if owner.tick(job) {
                    unpublished = Some(owner.view());
                }
            }
        })
        .map_err(|error| error.to_string())?;
    Ok(receiver)
}

fn send(e: &mut Engine, serial: &mut u64, command: Command) -> Result<(), Diagnostic> {
    let command_id = loop {
        *serial = serial
            .checked_add(1)
            .ok_or_else(|| Diagnostic::new("simulation.sequence_overflow", "command"))?;
        let candidate = Id::new(format!("lan-ui-{serial}"))?;
        if !e.command_id_taken(&candidate) {
            break candidate;
        }
    };
    e.command(CommandEnvelope {
        api_version: 1,
        command_id,
        project_id: e.project().project_id.clone(),
        expected_revision: Decimal(e.revision()),
        run_id: e.run_id().clone(),
        command,
    })
}
fn snapshot(
    e: &Engine,
    running: bool,
    error: Option<String>,
    epoch: u64,
    command_serial: u64,
    _bridges: std::collections::BTreeMap<Id, BridgeView>,
) -> Snapshot {
    let arp:Vec<_>=e.network().arp.iter().map(|((port,ip),entry)|serde_json::json!({"interface":port,"ip":ip,"mac":entry.mac,"expires_us":entry.expires_us})).collect();
    let mut vlan_sat = Vec::new();
    let sat: Vec<_> = e.network().sat.iter().filter_map(|(key, entry)| {
        let (switch, vlan, mac) = key.fields();
        if let Some(vid) = vlan {
            vlan_sat.push(VlanSatRow {
                device: switch.clone(), vlan: vid, mac: mac.into(),
                interface: entry.interface.clone(), expires: entry.expires_us,
            });
            None
        } else {
            Some(serde_json::json!({"switch":switch,"mac":mac,"interface":entry.interface,"expires_us":entry.expires_us}))
        }
    }).collect();
    let mut tables =
        serde_json::json!({"ARP":arp,"NAT":e.network().nat.entries.values().collect::<Vec<_>>()});
    if e.project()
        .switching
        .as_ref()
        .is_none_or(|config| !config.uses_vlan())
    {
        tables["SAT"] = serde_json::json!(sat);
    }
    Snapshot {
        wait_factor: e.network().wait_factor(),
        generation: e.generation(),
        seed: e.seed(),
        link_conditions: e.network().configured_links(),
        #[cfg(not(target_arch = "wasm32"))]
        bridges: _bridges,
        epoch,
        command_serial,
        revision: e.revision(),
        project: Arc::new(e.project().clone()),
        effective: Arc::new(e.network().effective_project(e.project())),
        hosts: Arc::new(e.apps().views(e.project())),
        sockets: e.network().transport.views(),
        nat: e.network().nat.entries.values().cloned().collect(),
        firewall: e.network().firewall.journal.clone(),
        tracked_connections: Arc::new(e.network().tracked_connections(None)),
        routes: e
            .network()
            .effective_project(e.project())
            .devices
            .iter()
            .filter(|d| d.kind != DeviceKind::Switch)
            .map(|d| (d.id.clone(), e.network().routing.views(d, e.now())))
            .collect(),
        rip_muted: e.network().routing.muted.clone(),
        trace: Arc::new(e.trace().to_vec()),
        classroom_keys: e.apps().classroom_keys(),
        now: e.now(),
        pending: e.pending(),
        running,
        tables: serde_json::to_string_pretty(&tables).unwrap(),
        vlan_sat,
        neighbors: e.network().neighbors().clone(),
        ipv6_interfaces: e
            .project()
            .devices
            .iter()
            .flat_map(|device| &device.interfaces)
            .filter(|nic| nic.ipv6.as_ref().is_some_and(|config| config.slaac))
            .map(|nic| {
                (
                    nic.id.clone(),
                    e.network().ipv6_interface_view(&nic.id, e.now()),
                )
            })
            .collect(),
        stp: Arc::new(e.network().spanning_tree_ports()),
        error,
        run_id: e.run_id().clone(),
    }
}

#[cfg(test)]
mod checkpoint_tests {
    use super::*;
    #[test]
    fn restored_worker_reserves_old_and_future_ids_without_losing_command_acknowledgements() {
        let id = |s: &str| Id::new(s).unwrap();
        let mut scenario: Scenario = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/valid/network-scenario.json"
        )))
        .unwrap();
        scenario.network_actions[0].id = id("lan-ui-2");
        let mut e = Engine::new(scenario, None, Limits::default()).unwrap();
        e.command(CommandEnvelope {
            api_version: 1,
            command_id: id("lan-ui-1"),
            project_id: e.project().project_id.clone(),
            run_id: e.run_id().clone(),
            expected_revision: Decimal(e.revision()),
            command: Command::PurgeArp {
                device: id("host-a"),
            },
        })
        .unwrap();
        let mut worker = Worker::from_engine(e.checkpoint().unwrap().restore().unwrap()).unwrap();
        worker.submit(Job::Command(Command::PurgeArp {
            device: id("host-a"),
        }));
        assert!(worker.pending_commands());
        worker.wait().unwrap();
        assert!(!worker.pending_commands());
        assert_eq!(worker.view.command_serial, 1);
        assert_eq!(worker.view.error, None);
        let (tx, rx) = mpsc::sync_channel(1);
        worker.capture(false, tx).unwrap();
        let r = sns_engine::Recording::from_bytes(
            &rx.recv_timeout(Duration::from_secs(10)).unwrap().unwrap(),
        )
        .unwrap();
        let replay = r.replay().unwrap();
        assert!(replay.command_id_taken(&id("lan-ui-3")));
    }
}
