use eframe::egui::{
    Align2, CornerRadius, FontId, Rect, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

use super::{BORDER, text_size};
use crate::theme::Theme;

/// Two pill-shaped halves, of which one is selected. Used for the Edit and Browse tabs.
pub fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    rect: Rect,
    current: &mut T,
    options: [(T, &str); 2],
) {
    let theme = Theme::of(ui.ctx());
    let radius = (rect.height() / 2.0) as u8;
    let middle = rect.center().x;
    let halves = [
        (
            Rect::from_min_max(rect.min, pos2(middle, rect.bottom())),
            CornerRadius {
                nw: radius,
                sw: radius,
                ..Default::default()
            },
        ),
        (
            Rect::from_min_max(pos2(middle, rect.top()), rect.max),
            CornerRadius {
                ne: radius,
                se: radius,
                ..Default::default()
            },
        ),
    ];

    // Labels sit slightly toward the middle, away from the round ends.
    for (((value, label), (half, corners)), nudge) in
        options.into_iter().zip(halves).zip([3.0, -2.0])
    {
        let response = ui.interact(half, ui.scope_id().with(label), Sense::click());
        if response.clicked() {
            *current = value;
        }
        let selected = *current == value;
        response
            .widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, label));
        let fill = if selected { theme.accent } else { theme.window };
        ui.painter()
            .rect_filled(half, corners, theme.interactive(fill, &response));
        ui.painter().text(
            half.center() + vec2(nudge, 0.0),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(text_size::BIG),
            theme.ink,
        );
    }

    let stroke = Stroke::new(BORDER, theme.ink);
    ui.painter()
        .rect_stroke(rect, radius, stroke, StrokeKind::Inside);
    ui.painter().vline(middle, rect.y_range(), stroke);
}
