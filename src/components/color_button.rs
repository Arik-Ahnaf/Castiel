use eframe::egui::color_picker::{Alpha, color_picker_color32};
use eframe::egui::{
    Color32, Popup, PopupCloseBehavior, Rect, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, vec2,
};

use super::RADIUS;
use super::menu::menu_frame;
use crate::icons::Icon;
use crate::theme::Theme;

/// A toolbar button that shows a color and opens a color picker.
pub fn color_button(ui: &mut Ui, icon: Icon, color: &mut Color32, label: &str) {
    let theme = Theme::of(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    ui.painter()
        .rect_filled(rect, RADIUS, theme.interactive(theme.surface, &response));
    let icon_rect = Rect::from_min_size(rect.min + vec2(6.0, 2.5), Vec2::splat(12.0));
    icon.paint(ui, icon_rect, theme.ink);
    let swatch = Rect::from_min_size(rect.min + vec2(4.0, 16.5), vec2(16.0, 5.0));
    ui.painter().rect(
        swatch,
        0,
        *color,
        Stroke::new(1.0, theme.ink),
        StrokeKind::Inside,
    );

    Popup::menu(&response)
        .frame(menu_frame(theme))
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            color_picker_color32(ui, color, Alpha::Opaque);
        });
    response.on_hover_text(label);
}
