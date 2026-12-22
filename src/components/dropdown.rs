use eframe::egui::{
    Align2, FontId, Popup, Rect, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use super::menu::{menu_frame, option_row};
use super::{BORDER, RADIUS, text_size};
use crate::icons::Icon;
use crate::theme::Theme;

/// A field that opens a list of options.
pub struct Dropdown<'a, T> {
    label: &'a str,
    options: &'a [(T, &'a str)],
    compact: bool,
}

impl<'a, T: Copy + PartialEq> Dropdown<'a, T> {
    /// The bordered field from the settings window. `label` is its accessible name.
    pub fn new(label: &'a str, options: &'a [(T, &'a str)]) -> Self {
        Self {
            label,
            options,
            compact: false,
        }
    }

    /// The small, borderless version from the toolbar.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// Shows the field. Returns whether the value changed.
    pub fn show(self, ui: &mut Ui, value: &mut T) -> bool {
        let theme = Theme::of(ui.ctx());
        let (size, font_size, inset, fill) = if self.compact {
            (vec2(80.0, 24.0), text_size::MEDIUM, 8.0, theme.surface)
        } else {
            (vec2(150.0, 26.0), text_size::BIG, 9.0, theme.panel)
        };

        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let current = self
            .options
            .iter()
            .find(|(option, _)| option == value)
            .map_or("", |(_, name)| name);
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::ComboBox, ui.is_enabled(), self.label);
            info.current_text_value = Some(current.to_owned());
            info
        });

        ui.painter()
            .rect_filled(rect, RADIUS, theme.interactive(fill, &response));
        if !self.compact {
            ui.painter().rect_stroke(
                rect,
                RADIUS,
                Stroke::new(BORDER, theme.ink),
                StrokeKind::Inside,
            );
        }
        let arrow = Rect::from_center_size(
            pos2(
                rect.right() - if self.compact { 11.0 } else { 17.0 },
                rect.center().y,
            ),
            Vec2::splat(14.0),
        );
        let text_area = Rect::from_min_max(rect.min, pos2(arrow.left(), rect.bottom()));
        ui.painter().with_clip_rect(text_area).text(
            pos2(rect.left() + inset, rect.center().y),
            Align2::LEFT_CENTER,
            current,
            FontId::proportional(font_size),
            theme.ink,
        );
        Icon::ArrowDown.paint(ui, arrow, theme.ink);

        let mut changed = false;
        Popup::menu(&response)
            .frame(menu_frame(theme))
            .gap(4.0)
            .width(size.x)
            .show(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (option, name) in self.options {
                    let width = size.x - 12.0;
                    if option_row(ui, name, option == value, width).clicked() {
                        changed = option != value;
                        *value = *option;
                    }
                }
            });
        changed
    }
}
