use eframe::egui::{
    FontId, Popup, Rect, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2,
    text::{LayoutJob, TextWrapping},
    vec2,
};

use super::menu::{menu_frame, option_row, option_width};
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
        let mut job = LayoutJob::simple_singleline(
            current.to_owned(),
            FontId::proportional(font_size),
            theme.ink,
        );
        // A name that is too long ends with an ellipsis.
        job.wrap = TextWrapping::truncate_at_width(arrow.left() - rect.left() - inset);
        let galley = ui.painter().layout_job(job);
        let text_pos = pos2(rect.left() + inset, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(text_pos, galley, theme.ink);
        Icon::ArrowDown.paint(ui, arrow, theme.ink);

        let names = self.options.iter().map(|(_, name)| *name);
        let row_width = names
            .map(|name| option_width(ui, name))
            .fold(size.x - 12.0, f32::max);
        let mut changed = false;
        Popup::menu(&response)
            .frame(menu_frame(theme))
            .gap(4.0)
            .width(row_width + 12.0)
            .show(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (option, name) in self.options {
                    if option_row(ui, name, option == value, row_width).clicked() {
                        changed = option != value;
                        *value = *option;
                    }
                }
            });
        changed
    }
}
