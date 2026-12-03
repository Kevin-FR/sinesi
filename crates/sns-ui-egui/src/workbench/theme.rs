//! Palette de l’atelier clair. Le fond des outils, le papier du canevas et
//! les surfaces de saisie sont des niveaux distincts.

use egui::{Color32, CornerRadius, Stroke, Theme, Ui};

pub(super) const LIGHT_INK: Color32 = Color32::from_rgb(0x18, 0x28, 0x3D);
pub(super) const LIGHT_MUTED: Color32 = Color32::from_rgb(0x4C, 0x60, 0x74);
pub(super) const LIGHT_ACCENT: Color32 = Color32::from_rgb(0x17, 0x45, 0x99);
pub(super) const LIGHT_LINE: Color32 = Color32::from_rgb(0xBC, 0xC9, 0xD8);
pub(super) const LIGHT_SELECTION: Color32 = Color32::from_rgb(0xDA, 0xE7, 0xFA);
const PANEL: Color32 = Color32::from_rgb(0xEF, 0xF3, 0xF8);
const HOVER: Color32 = Color32::from_rgb(0xE6, 0xEE, 0xFA);

/// Installe la palette claire Sinesi; la palette sombre n’est pas modifiée.
pub(super) fn install(ctx: &egui::Context) {
    ctx.style_mut_of(Theme::Light, light);
}

fn light(style: &mut egui::Style) {
    style.spacing.interact_size.y = 23.;
    style.spacing.button_padding.x = 9.;
    let v = &mut style.visuals;
    v.panel_fill = PANEL;
    v.window_fill = Color32::WHITE;
    v.window_stroke = Stroke::new(1., LIGHT_LINE);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(6);
    v.faint_bg_color = Color32::from_rgb(0xE8, 0xEE, 0xF6);
    v.extreme_bg_color = Color32::WHITE;
    v.code_bg_color = Color32::from_rgb(0xE8, 0xEE, 0xF6);
    v.weak_text_color = Some(LIGHT_MUTED);
    v.hyperlink_color = LIGHT_ACCENT;
    v.warn_fg_color = Color32::from_rgb(0x92, 0x46, 0x0B);
    v.error_fg_color = Color32::from_rgb(0xB9, 0x1C, 0x1C);
    v.selection.bg_fill = LIGHT_SELECTION;
    v.selection.stroke = Stroke::new(1., LIGHT_ACCENT);
    v.text_cursor.stroke = Stroke::new(2., LIGHT_ACCENT);

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = PANEL;
    w.noninteractive.weak_bg_fill = PANEL;
    w.noninteractive.bg_stroke = Stroke::new(1., LIGHT_LINE);
    w.noninteractive.fg_stroke = Stroke::new(1., LIGHT_INK);
    w.noninteractive.corner_radius = CornerRadius::same(6);

    w.inactive.bg_fill = Color32::WHITE;
    w.inactive.weak_bg_fill = Color32::WHITE;
    w.inactive.bg_stroke = Stroke::new(1., LIGHT_LINE);
    w.inactive.fg_stroke = Stroke::new(1., LIGHT_INK);
    w.inactive.corner_radius = CornerRadius::same(6);

    w.hovered.bg_fill = HOVER;
    w.hovered.weak_bg_fill = HOVER;
    w.hovered.bg_stroke = Stroke::new(1., LIGHT_ACCENT);
    w.hovered.fg_stroke = Stroke::new(1.5, LIGHT_INK);
    w.hovered.corner_radius = CornerRadius::same(6);

    w.active.bg_fill = LIGHT_SELECTION;
    w.active.weak_bg_fill = LIGHT_SELECTION;
    w.active.bg_stroke = Stroke::new(2., LIGHT_ACCENT);
    w.active.fg_stroke = Stroke::new(2., LIGHT_INK);
    w.active.corner_radius = CornerRadius::same(6);

    w.open.bg_fill = Color32::WHITE;
    w.open.weak_bg_fill = HOVER;
    w.open.bg_stroke = Stroke::new(1., LIGHT_ACCENT);
    w.open.fg_stroke = Stroke::new(1., LIGHT_INK);
    w.open.corner_radius = CornerRadius::same(6);
}

/// Choisit une couleur selon le thème effectif du panneau.
pub(super) fn tone(ui: &Ui, dark: Color32, light: Color32) -> Color32 {
    if ui.visuals().dark_mode { dark } else { light }
}

pub(super) fn error(ui: &Ui) -> Color32 {
    tone(ui, Color32::LIGHT_RED, ui.visuals().error_fg_color)
}

pub(super) fn warning(ui: &Ui) -> Color32 {
    tone(ui, Color32::LIGHT_YELLOW, ui.visuals().warn_fg_color)
}
