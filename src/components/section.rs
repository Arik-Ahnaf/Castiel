use eframe::egui::{Align2, FontId, Sense, Stroke, Ui, Vec2, pos2, vec2};

use super::{BORDER, text_size, toggle};
use crate::theme::Theme;

/// Width of a settings column.
const WIDTH: f32 = 150.0;

/// A centered, underlined heading.
pub fn section_header(ui: &mut Ui, title: &str) {
    let theme = Theme::of(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(WIDTH, 14.0), Sense::hover());
    ui.painter().text(
        pos2(rect.center().x, rect.top() + 5.0),
        Align2::CENTER_CENTER,
        title,
        FontId::proportional(text_size::MEDIUM),
        theme.ink,
    );
    let line = rect.center().x - 50.0..=rect.center().x + 50.0;
    ui.painter()
        .hline(line, rect.top() + 14.0, Stroke::new(BORDER, theme.accent));
}

/// A label with a field below it.
pub fn labeled<R>(ui: &mut Ui, label: &str, field: impl FnOnce(&mut Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        paint_label(ui, label, vec2(WIDTH, 9.0));
        field(ui)
    })
    .inner
}

/// A label with a switch on the same line.
pub fn labeled_toggle(ui: &mut Ui, label: &str, on: &mut bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        paint_label(ui, label, vec2(WIDTH - 36.0, 18.0));
        toggle(ui, on, label);
    });
}

fn paint_label(ui: &mut Ui, label: &str, size: Vec2) {
    let theme = Theme::of(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(text_size::MEDIUM),
        theme.ink,
    );
}
