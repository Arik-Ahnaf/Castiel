use eframe::egui::{Align2, FontId, Response, Role, Sense, Ui, Vec2, Widget, WidgetInfo, vec2};

use super::{RADIUS, text_size};
use crate::theme::Theme;

/// The main action button, such as Export and Save.
pub struct Button<'a> {
    label: &'a str,
}

impl<'a> Button<'a> {
    pub const SIZE: Vec2 = vec2(80.0, 30.0);

    pub fn new(label: &'a str) -> Self {
        Self { label }
    }
}

impl Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = Theme::of(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(Self::SIZE, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), self.label));
        ui.painter()
            .rect_filled(rect, RADIUS, theme.interactive(theme.accent, &response));
        ui.painter().text(
            // The design sets the label slightly above the middle.
            rect.center() - vec2(0.0, 2.0),
            Align2::CENTER_CENTER,
            self.label,
            FontId::proportional(text_size::BIG),
            theme.ink,
        );
        response
    }
}
