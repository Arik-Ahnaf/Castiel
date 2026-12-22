use eframe::egui::{Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2};

use super::BORDER;
use crate::theme::Theme;

/// An on/off switch. `label` is its accessible name.
pub fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let theme = Theme::of(ui.ctx());
    let (rect, mut response) = ui.allocate_exact_size(vec2(36.0, 18.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), *on, label));

    let position = ui.ctx().animate_bool(response.id, *on);
    let fill = theme.panel.lerp_to_gamma(theme.accent, position);
    let knob = pos2(rect.left() + 9.0 + 18.0 * position, rect.center().y);
    ui.painter()
        .rect_filled(rect, 9, theme.interactive(fill, &response));
    ui.painter()
        .rect_stroke(rect, 9, Stroke::new(BORDER, theme.ink), StrokeKind::Inside);
    ui.painter().circle_filled(knob, 4.0, theme.ink);
    response
}
