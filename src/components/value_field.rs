use std::ops::RangeInclusive;

use eframe::egui::{
    Align, DragValue, FontId, Layout, Rect, Response, Sense, TextStyle, Ui, UiBuilder, Widget,
    pos2, vec2,
};

use super::{Glyph, RADIUS, text_size};
use crate::theme::Theme;

/// A number with an icon. Drag it to change it, or click it to type.
pub struct ValueField<'a> {
    glyph: Glyph,
    value: &'a mut f32,
    range: RangeInclusive<f32>,
    label: &'a str,
    width: f32,
}

impl<'a> ValueField<'a> {
    pub fn new(
        glyph: Glyph,
        value: &'a mut f32,
        range: RangeInclusive<f32>,
        label: &'a str,
    ) -> Self {
        Self {
            glyph,
            value,
            range,
            label,
            width: 48.0,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

impl Widget for ValueField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = Theme::of(ui.ctx());
        let (rect, _) = ui.allocate_exact_size(vec2(self.width, 24.0), Sense::hover());
        ui.painter().rect_filled(rect, RADIUS, theme.surface);

        let glyph_rect = Rect::from_min_size(rect.min + vec2(7.5, 5.0), vec2(14.0, 14.0));
        self.glyph.paint(ui, glyph_rect, theme.ink);

        let value_rect = Rect::from_min_max(pos2(glyph_rect.right() + 1.0, rect.top()), rect.max);
        let builder = UiBuilder::new()
            .max_rect(value_rect)
            .layout(Layout::left_to_right(Align::Center));
        let response = ui
            .scope_builder(builder, |ui| {
                let style = ui.style_mut();
                style
                    .text_styles
                    .insert(TextStyle::Button, FontId::proportional(text_size::MEDIUM));
                style.drag_value_text_style = TextStyle::Button;
                style.spacing.button_padding = vec2(2.0, 0.0);
                style.spacing.interact_size = value_rect.size();
                let widgets = &mut style.visuals.widgets;
                widgets.inactive.weak_bg_fill = theme.surface;
                widgets.hovered.weak_bg_fill = theme.surface;
                widgets.active.weak_bg_fill = theme.surface;
                ui.add_sized(
                    value_rect.size(),
                    DragValue::new(self.value)
                        .range(self.range)
                        .speed(0.5)
                        .max_decimals(0),
                )
            })
            .inner;
        response.on_hover_text(self.label)
    }
}
