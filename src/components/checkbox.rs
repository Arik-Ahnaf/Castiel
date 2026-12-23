use eframe::egui::{
    Align2, FontId, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2,
};

use super::{BORDER, RADIUS, text_size};
use crate::icons::Icon;
use crate::theme::Theme;

/// A checkbox with its label to the right. A click on either changes it.
pub fn checkbox(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    const SIZE: f32 = 18.0;
    const GAP: f32 = 8.0;

    let theme = Theme::of(ui.ctx());
    let font = FontId::proportional(text_size::MEDIUM);
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), theme.ink);
    let size = Vec2::new(SIZE + GAP + text.size().x, SIZE);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), *on, label));

    let square = Rect::from_min_size(rect.min, Vec2::splat(SIZE));
    let fill = if *on { theme.accent } else { theme.panel };
    let stroke = Stroke::new(BORDER, theme.ink);
    ui.painter()
        .rect_filled(square, RADIUS, theme.interactive(fill, &response));
    ui.painter()
        .rect_stroke(square, RADIUS, stroke, StrokeKind::Inside);
    if *on {
        let icon = Rect::from_center_size(square.center(), Vec2::splat(14.0));
        Icon::Check.paint(ui, icon, theme.ink);
    }
    ui.painter().text(
        pos2(square.right() + GAP, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        theme.ink,
    );
    response
}
