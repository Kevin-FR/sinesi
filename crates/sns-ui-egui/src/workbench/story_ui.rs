//! "The packet's journey" panel shown under the canvas while testing.
use super::*;
use crate::story::{Step, Tone};

const STEPS: usize = 40;

pub(super) struct Review {
    run: Id,
    trace_end: usize,
    last_event: Id,
    index: usize,
}

impl Workbench {
    pub(super) fn story_steps(&self) -> (Vec<Step>, Option<usize>) {
        if self.mode != Mode::Simulation || !self.worker.current() {
            return (vec![], None);
        }
        let trace = self.trace();
        let review = self.story_review.as_ref().filter(|review| {
            &review.run == self.run_id()
                && trace
                    .get(review.trace_end)
                    .is_some_and(|event| event.event_id == review.last_event)
        });
        let (trace, index) = review.map_or((trace, None), |review| {
            (&trace[..=review.trace_end], Some(review.index))
        });
        let steps = crate::story::recent(&self.worker.view.project, self.language, trace, STEPS);
        let index = index.filter(|&index| index < steps.len());
        (steps, index)
    }

    pub(super) fn story_panel(
        &mut self,
        ui: &mut egui::Ui,
        height: f32,
        steps: &[Step],
        mut reviewed: Option<usize>,
    ) {
        let l = self.language;
        egui::Frame::group(ui.style())
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height((height - 24.).max(60.));
                let title = egui::RichText::new(l.text("story_title"))
                    .strong()
                    .size(16.);
                if steps.is_empty() {
                    ui.label(title);
                    ui.label(l.text("story_empty"));
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(title);
                    if ui
                        .button(l.text(if reviewed.is_some() {
                            "story_live"
                        } else {
                            "story_review"
                        }))
                        .clicked()
                    {
                        self.story_review = if reviewed.is_some() {
                            None
                        } else {
                            self.trace().last().map(|event| Review {
                                run: self.run_id().clone(),
                                trace_end: self.trace().len() - 1,
                                last_event: event.event_id.clone(),
                                index: 0,
                            })
                        };
                        reviewed = self.story_review.as_ref().map(|review| review.index);
                        ui.ctx().request_repaint();
                    }
                });
                if let Some(index) = reviewed {
                    self.story_review_card(ui, steps, index);
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("packet-story")
                        .stick_to_bottom(true)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for (index, step) in steps.iter().enumerate() {
                                self.story_row(ui, step, index);
                            }
                        });
                }
            });
    }

    fn story_review_card(&mut self, ui: &mut egui::Ui, steps: &[Step], mut index: usize) {
        let l = self.language;
        let previous_index = index;
        let (previous, next) = ui
            .horizontal_wrapped(|ui| {
                let previous =
                    ui.add_enabled(index > 0, egui::Button::new(l.text("story_previous")));
                let next = ui.add_enabled(
                    index + 1 < steps.len(),
                    egui::Button::new(l.text("story_next")),
                );
                (previous, next)
            })
            .inner;
        // Keep focus in the review when the activated button becomes disabled.
        if previous.clicked() {
            index -= 1;
            if index == 0 && previous.has_focus() {
                next.request_focus();
            }
        } else if next.clicked() {
            index += 1;
            if index + 1 == steps.len() && next.has_focus() {
                previous.request_focus();
            }
        }
        if index != previous_index {
            self.story_review.as_mut().unwrap().index = index;
            ui.ctx().request_repaint();
        }
        let step = &steps[index];
        let progress = l
            .format(
                "story_progress",
                &[
                    ("current", &(index + 1).to_string()),
                    ("total", &steps.len().to_string()),
                ],
            )
            .unwrap();
        let time = self.trace()[step.event_index].time_us.0;
        let timestamp = l
            .format("story_simulated_at", &[("time", &time.to_string())])
            .unwrap();
        let accent = tone_color(step.tone);
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("packet-story-review")
            .auto_shrink([false, false]);
        if index != previous_index {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show(ui, |ui| {
            egui::Frame::new()
                .fill(ui.visuals().faint_bg_color)
                .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                .corner_radius(8)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(progress).strong());
                        ui.label(egui::RichText::new(timestamp).small());
                    });
                    ui.add(
                        egui::ProgressBar::new((index + 1) as f32 / steps.len() as f32)
                            .desired_height(4.)
                            .fill(accent),
                    );
                    self.story_text(ui, step);
                });
        });
    }

    fn story_row(&mut self, ui: &mut egui::Ui, step: &Step, index: usize) {
        ui.horizontal(|ui| {
            let (badge, _) = ui.allocate_exact_size(Vec2::splat(22.), Sense::hover());
            ui.painter()
                .circle_filled(badge.center(), 11., tone_color(step.tone));
            ui.painter().text(
                badge.center(),
                egui::Align2::CENTER_CENTER,
                (index + 1).to_string(),
                egui::FontId::proportional(11.),
                Color32::WHITE,
            );
            ui.vertical(|ui| self.story_text(ui, step));
        });
    }

    fn story_text(&mut self, ui: &mut egui::Ui, step: &Step) {
        let mut text = egui::RichText::new(&step.text).size(14.5);
        if matches!(step.tone, Tone::Success | Tone::Failure) {
            text = text.strong();
        }
        let event = &self.trace()[step.event_index];
        if event.kind == "ndp.timeout" {
            let event = event.event_id.clone();
            if ui
                .push_id(&event, |ui| ui.add(egui::Button::new(text).wrap()))
                .inner
                .clicked()
                && let Err(error) = self.open_story_fact(&event)
            {
                self.error = Some(error.to_string());
            }
        } else {
            ui.add(egui::Label::new(text).wrap());
        }
        if self.expert() {
            ui.label(egui::RichText::new(&step.detail).monospace().small().weak());
        }
    }
}

fn tone_color(tone: Tone) -> Color32 {
    match tone {
        Tone::Go => Color32::from_rgb(0xC2, 0x41, 0x0C),
        Tone::Info => Color32::from_rgb(0x6D, 0x28, 0xD9),
        Tone::Success => Color32::from_rgb(0x15, 0x80, 0x3D),
        Tone::Failure => Color32::from_rgb(0xB9, 0x1C, 0x1C),
    }
}
