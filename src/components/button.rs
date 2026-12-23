use eframe::egui::{
    Align2, FontId, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, Widget, WidgetInfo, vec2,
};

use super::{BORDER, RADIUS, text_size};
use crate::theme::Theme;

/// The main action button, such as Export and Save.
pub struct Button<'a> {
    label: &'a str,
    width: f32,
    outlined: bool,
}

impl<'a> Button<'a> {
    pub const SIZE: Vec2 = vec2(80.0, 30.0);

    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            width: Self::SIZE.x,
            outlined: false,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// For the less important of two buttons: a border instead of a color.
    pub fn outlined(mut self) -> Self {
        self.outlined = true;
        self
    }
}

impl Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = Theme::of(ui.ctx());
        let size = vec2(self.width, Self::SIZE.y);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), self.label));
        let fill = if self.outlined {
            theme.surface
        } else {
            theme.accent
        };
        ui.painter()
            .rect_filled(rect, RADIUS, theme.interactive(fill, &response));
        if self.outlined {
            let stroke = Stroke::new(BORDER, theme.ink);
            ui.painter()
                .rect_stroke(rect, RADIUS, stroke, StrokeKind::Inside);
        }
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
