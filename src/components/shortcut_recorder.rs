use eframe::egui::{
    Align2, FontId, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, vec2,
};

use super::{BORDER, RADIUS, dashed_box, text_size};
use crate::theme::Theme;

/// Shows a shortcut, and a button that starts and stops recording a new one. The caller handles
/// the keys that are pressed meanwhile. `label` is the button's accessible name.
pub fn shortcut_recorder(
    ui: &mut Ui,
    label: &str,
    shortcut: &str,
    recording: &mut bool,
    enabled: bool,
) -> Response {
    let theme = Theme::of(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(150.0, 26.0), Sense::hover());
    let field = Rect::from_min_size(rect.min, vec2(120.0, 26.0));
    let button = Rect::from_min_size(rect.min + vec2(124.0, 0.0), Vec2::splat(26.0));
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(button, ui.scope_id().with((label, "record")), sense);
    if response.clicked() {
        *recording = !*recording;
    }
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, *recording, label));

    ui.scope(|ui| {
        if !enabled {
            ui.multiply_opacity(0.4);
        }
        let border = Stroke::new(BORDER, theme.ink);
        ui.painter().rect_filled(field, RADIUS, theme.window);
        let (text, color) = if *recording {
            ui.painter()
                .rect_stroke(field, RADIUS, border, StrokeKind::Inside);
            ("Press keys...", theme.ink)
        } else {
            dashed_box(ui, field, theme.ink);
            (shortcut, theme.ink.gamma_multiply(0.6))
        };
        // Long shortcuts get smaller letters.
        let layout = |size: f32| {
            let font = FontId::proportional(size);
            ui.painter().layout_no_wrap(text.to_owned(), font, color)
        };
        let mut galley = layout(text_size::MEDIUM);
        let space = field.width() - 20.0;
        if galley.size().x > space {
            galley = layout(text_size::MEDIUM * space / galley.size().x);
        }
        let place = Align2::LEFT_CENTER.anchor_size(field.left_center(), galley.size());
        ui.painter()
            .galley(place.min + vec2(11.0, 0.0), galley, color);

        let fill = if *recording {
            theme.danger
        } else {
            theme.accent
        };
        ui.painter()
            .rect_filled(button, RADIUS, theme.interactive(fill, &response));
        if *recording {
            let stop = Rect::from_center_size(button.center(), Vec2::splat(10.0));
            ui.painter().rect_filled(stop, 2, theme.ink);
        } else {
            ui.painter()
                .circle(button.center(), 5.0, theme.danger, border);
        }
    });
    response
}
