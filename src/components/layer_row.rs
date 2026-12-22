use eframe::egui::{
    Align2, FontId, Rect, Response, Role, Sense, Stroke, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use super::{RADIUS, text_size};
use crate::icons::Icon;
use crate::theme::Theme;

/// One row in the layers panel.
pub struct LayerRow<'a> {
    pub icon: Icon,
    pub name: &'a str,
    pub selected: bool,
    pub visible: bool,
    pub locked: bool,
}

pub struct LayerRowResponse {
    pub row: Response,
    pub visibility_clicked: bool,
}

impl LayerRow<'_> {
    pub const SIZE: Vec2 = vec2(114.0, 30.0);

    pub fn show(self, ui: &mut Ui) -> LayerRowResponse {
        let theme = Theme::of(ui.ctx());
        let (rect, row) = ui.allocate_exact_size(Self::SIZE, Sense::click());
        row.widget_info(|| {
            WidgetInfo::selected(Role::Button, ui.is_enabled(), self.selected, self.name)
        });
        let fill = if self.selected {
            theme.accent
        } else {
            theme.surface
        };
        ui.painter()
            .rect_filled(rect, RADIUS, theme.interactive(fill, &row));

        let icon_at = |x: f32| Rect::from_min_size(rect.min + vec2(x, 8.0), Vec2::splat(14.0));
        let faded = theme
            .ink
            .gamma_multiply(if self.visible { 1.0 } else { 0.45 });
        self.icon.paint(ui, icon_at(6.0), faded);

        let name_end = if self.locked { 74.0 } else { 90.0 };
        let name_rect = Rect::from_min_max(
            rect.min + vec2(26.0, 0.0),
            pos2(rect.left() + name_end, rect.bottom()),
        );
        ui.painter().with_clip_rect(name_rect).text(
            name_rect.left_center(),
            Align2::LEFT_CENTER,
            self.name,
            FontId::proportional(text_size::MEDIUM),
            faded,
        );
        if self.locked {
            Icon::Lock.paint(ui, icon_at(77.0).shrink(1.0), theme.ink);
        }

        let eye_rect = icon_at(94.0);
        let eye = ui.interact(eye_rect.expand(4.0), row.id.with("eye"), Sense::click());
        let label = if self.visible { "Hide" } else { "Show" };
        eye.widget_info(|| {
            let label = format!("{label} {}", self.name);
            WidgetInfo::labeled(Role::Button, ui.is_enabled(), label)
        });
        Icon::Eye.paint(ui, eye_rect, faded);
        if !self.visible {
            ui.painter().line_segment(
                [
                    eye_rect.left_top() + vec2(1.0, 1.0),
                    eye_rect.right_bottom() - vec2(1.0, 1.0),
                ],
                Stroke::new(1.5, theme.ink),
            );
        }

        LayerRowResponse {
            row,
            visibility_clicked: eye.on_hover_text(label).clicked(),
        }
    }
}
