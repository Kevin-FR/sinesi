//! Controls and observations for the protected classroom.
use super::*;

#[derive(Default)]
pub(super) struct ClassroomActions {
    pub(super) broadcast: Option<bool>,
    pub(super) hand_in: bool,
    pub(super) undo_revision: Option<u64>,
}

impl Workbench {
    pub fn broadcast_classroom_simulation(&mut self, enabled: bool) -> Result<(), Diagnostic> {
        if !self.collaboration.protected {
            return Err(Diagnostic::new("collab.protection_required", "session"));
        }
        if self.collaboration.role != Some(Role::Host) || !self.collaboration.ready {
            return Err(Diagnostic::new("collab.projection_refused", "session"));
        }
        if enabled && self.mode != Mode::Simulation {
            return Err(Diagnostic::new("collab.projection_refused", "session"));
        }
        if self.collaboration.broadcast == enabled {
            return Ok(());
        }
        if !enabled {
            self.end_classroom_projection()?;
        }
        self.collaboration.broadcast = enabled;
        Ok(())
    }

    pub(in crate::workbench) fn end_classroom_projection(&mut self) -> Result<(), Diagnostic> {
        let collaboration = &mut self.collaboration;
        if let Some((epoch, projection)) = collaboration.published.as_ref()
            && projection.simulation.is_some()
            && collaboration.session.is_some()
        {
            let mut end = projection.clone();
            end.sequence.0 += 1;
            end.simulation = None;
            collaboration.send(Action::Publish(end.clone()))?;
            collaboration.published = Some((*epoch, end));
        }
        collaboration.broadcast = false;
        Ok(())
    }

    pub fn classroom_projection(&self) -> Option<&Projection> {
        self.collaboration.projection.as_ref().filter(|value| {
            value.revision.0 == self.editor.revision() && !self.collaboration.offline
        })
    }

    pub fn hand_in_mission_report(&mut self) -> Result<(), Diagnostic> {
        if !self.collaboration.protected {
            return Err(Diagnostic::new("collab.protection_required", "session"));
        }
        if !self.collaboration.is_participant()
            || !self.collaboration.ready
            || self.collaboration.offline
            || self.collaboration.report_pending.is_some()
        {
            return Err(Diagnostic::new("collab.waiting", "report"));
        }
        let report = self
            .mission_report()
            .or_else(|| self.collaboration.mission_to_submit.clone())
            .ok_or_else(|| Diagnostic::new("collab.no_report", "mission"))?;
        self.collaboration.serial += 1;
        let id = Id::new(format!("report-{}", self.collaboration.serial))?;
        self.collaboration.send(Action::HandIn(MissionSubmission {
            id: id.clone(),
            mission: report.mission,
            hints_used: report.hints_used as u8,
            stars: report.stars,
            objectives: report
                .objectives
                .into_iter()
                .map(|objective| (objective.id, objective.done))
                .collect(),
        }))?;
        self.collaboration.report_pending = Some(id);
        self.collaboration.report_delivered = false;
        Ok(())
    }

    pub fn undo_collaboration_revision(&mut self, revision: u64) -> Result<(), Diagnostic> {
        if self.mode != Mode::Design {
            return Err(Diagnostic::new("collab.waiting", "session"));
        }
        self.collaboration.submit(
            self.editor.revision(),
            Intent::UndoSelection {
                revision: Decimal(revision),
            },
        )
    }

    pub(super) fn publish_classroom_projection(&mut self) {
        let collaboration = &mut self.collaboration;
        if collaboration.role != Some(Role::Host)
            || !collaboration.ready
            || collaboration
                .sent_at
                .is_some_and(|sent| sent.elapsed() < Duration::from_millis(500))
        {
            return;
        }
        if collaboration.broadcast && self.mode == Mode::Simulation && !self.worker.current() {
            return;
        }
        let view = &self.worker.view;
        let state = (collaboration.broadcast && self.mode == Mode::Simulation).then(|| {
            SimulationObservation {
                time_us: Decimal(view.now),
                running: view.running,
                events: view
                    .trace
                    .iter()
                    .skip(view.trace.len().saturating_sub(MAX_OBSERVED_EVENTS))
                    .map(|event| ObservedEvent {
                        sequence: event.sequence,
                        time_us: event.time_us,
                        kind: event.kind.clone(),
                        device: event.device_id.clone(),
                    })
                    .collect(),
            }
        });
        let revision = Decimal(self.editor.revision());
        let new_epoch = |epoch, projection: &Projection| {
            epoch != view.epoch
                || projection.revision != revision
                || projection.simulation.is_none() && state.is_some()
        };
        let (generation, sequence) = match &collaboration.published {
            None if state.is_none() => return,
            None => (1, 1),
            Some((_, previous)) if previous.simulation.is_none() && state.is_none() => return,
            Some((epoch, previous)) if new_epoch(*epoch, previous) => {
                (previous.generation.0 + 1, 1)
            }
            Some((_, previous)) if previous.simulation == state => return,
            Some((_, previous)) => (previous.generation.0, previous.sequence.0 + 1),
        };
        let projection = Projection {
            generation: Decimal(generation),
            sequence: Decimal(sequence),
            revision,
            simulation: state,
        };
        if collaboration
            .send(Action::Publish(projection.clone()))
            .is_ok()
        {
            collaboration.sent_at = Some(Instant::now());
            collaboration.published = Some((view.epoch, projection));
        }
    }

    pub(super) fn classroom_controls(&self, ui: &mut egui::Ui, host: bool) -> ClassroomActions {
        let l = self.language;
        let mut actions = ClassroomActions::default();
        if self.collaboration.protected
            && host
            && (self.mode == Mode::Simulation || self.collaboration.broadcast)
        {
            let mut enabled = self.collaboration.broadcast;
            if ui
                .checkbox(&mut enabled, l.text("collab.broadcast"))
                .changed()
            {
                actions.broadcast = Some(enabled);
            }
        }
        if self.collaboration.protected && !host {
            self.show_classroom_projection(ui);
            if self.collaboration.report_delivered {
                ui.label(l.text("collab.report_delivered"));
            }
            if !self.collaboration.offline
                && (self.collaboration.mission_to_submit.is_some()
                    || self.missions.active.is_some())
                && ui
                    .add_enabled(
                        self.collaboration.ready && self.collaboration.report_pending.is_none(),
                        egui::Button::new(l.text("collab.hand_in_report")),
                    )
                    .clicked()
            {
                actions.hand_in = true;
            }
        }
        if !self.collaboration.reports.is_empty() {
            ui.heading(l.text("collab.received_reports"));
            egui::ScrollArea::vertical()
                .id_salt("classroom-reports")
                .max_height(170.)
                .show(ui, |ui| {
                    for (name, report) in &self.collaboration.reports {
                        ui.collapsing(format!("{name} · {}", report.mission), |ui| {
                            if let Some(stars) = report.stars {
                                ui.label(
                                    l.format("mission_stars", &[("count", &stars.to_string())])
                                        .unwrap(),
                                );
                            }
                            for (objective, done) in &report.objectives {
                                ui.label(format!("{} {objective}", if *done { "✓" } else { "○" }));
                            }
                        });
                    }
                });
        }
        if self.collaboration.protected
            && self.mode == Mode::Design
            && !self.collaboration.is_observer()
            && !self.collaboration.offline
            && !self.collaboration.recent_moves.is_empty()
        {
            ui.collapsing(l.text("collab.selective_history"), |ui| {
                for revision in self.collaboration.recent_moves.iter().rev() {
                    let label = l
                        .format(
                            "collab.undo_revision",
                            &[("revision", &revision.to_string())],
                        )
                        .unwrap();
                    if ui
                        .add_enabled(
                            self.collaboration.pending.is_none(),
                            egui::Button::new(label),
                        )
                        .clicked()
                    {
                        actions.undo_revision = Some(*revision);
                    }
                }
            });
        }
        actions
    }

    fn show_classroom_projection(&self, ui: &mut egui::Ui) {
        let Some(state) = self
            .classroom_projection()
            .and_then(|projection| projection.simulation.as_ref())
        else {
            return;
        };
        let language = self.language;
        ui.heading(language.text("collab.shared_simulation"));
        ui.horizontal(|ui| {
            ui.label(format!("{} µs", state.time_us.0));
            ui.label(language.text(if state.running {
                "collab.simulation_running"
            } else {
                "collab.simulation_paused"
            }));
        });
        egui::ScrollArea::vertical()
            .id_salt("classroom-projection")
            .max_height(150.)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for event in &state.events {
                    let device = self
                        .project()
                        .device(&event.device)
                        .map_or(event.device.as_str(), |device| &device.label);
                    ui.label(format!("{} · {device} · {}", event.time_us.0, event.kind));
                }
            });
    }
}
