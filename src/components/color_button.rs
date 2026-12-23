use eframe::egui::{
    Color32, Popup, PopupCloseBehavior, Rect, RectAlign, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, vec2,
};

use super::RADIUS;
use super::color_picker::{self, color_picker};
use super::menu::menu_frame;
use crate::icons::Icon;
use crate::theme::Theme;

/// A toolbar button that shows a color and opens a color picker.
pub fn color_button(ui: &mut Ui, icon: Icon, color: &mut Color32, label: &str) {
    let theme = Theme::of(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
    let popup_id = Popup::default_response_id(&response);
    let open = Popup::is_id_open(ui.ctx(), popup_id);
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), open, label));
    let fill = if open { theme.accent } else { theme.surface };
    ui.painter()
        .rect_filled(rect, RADIUS, theme.interactive(fill, &response));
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

    // Hangs from the toolbar's lower edge, in line with the button's right side.
    let picker = Popup::menu(&response)
        .frame(menu_frame(theme).inner_margin(color_picker::MARGIN))
        .align(RectAlign::BOTTOM_END)
        .gap(8.0)
        .width(color_picker::WIDTH)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| color_picker(ui, popup_id, color));
    if picker.is_none() {
        color_picker::forget(ui.ctx(), popup_id);
        response.on_hover_text(label);
    }
}
