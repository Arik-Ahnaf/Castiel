use eframe::egui::{Color32, CornerRadius, Id, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, pos2};

use super::RADIUS;
use crate::theme::{Theme, shadow};

/// The edge of the preview area that a panel is docked to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
}

/// Paints a docked panel, and keeps clicks on it from reaching the canvas below.
pub fn docked_panel(ui: &mut Ui, rect: Rect, side: Side, id: &str) {
    let theme = Theme::of(ui.ctx());
    let (offset, corners) = match side {
        Side::Left => (
            [4, 4],
            CornerRadius {
                ne: RADIUS,
                se: RADIUS,
                ..Default::default()
            },
        ),
        Side::Right => (
            [-4, 4],
            CornerRadius {
                nw: RADIUS,
                sw: RADIUS,
                ..Default::default()
            },
        ),
        Side::Top => (
            [0, 4],
            CornerRadius {
                sw: RADIUS,
                se: RADIUS,
                ..Default::default()
            },
        ),
    };
    ui.interact(rect, Id::unique(id), Sense::click_and_drag());
    ui.painter().add(shadow(offset).as_shape(rect, corners));
    ui.painter().rect_filled(rect, corners, theme.toolbar);
}

/// A rounded box with a dashed border, for empty states.
pub fn dashed_box(ui: &Ui, rect: Rect, color: Color32) {
    let rect = rect.shrink(1.0);
    let radius = f32::from(RADIUS) - 1.0;
    let corner = |center: Pos2, start: f32| {
        (0..=4).map(move |step| {
            let angle = (start + step as f32 * 22.5).to_radians();
            center + radius * Vec2::angled(angle)
        })
    };
    let inner = rect.shrink(radius);
    let mut points = vec![pos2(inner.left(), rect.top())];
    points.extend(corner(inner.right_top(), -90.0));
    points.extend(corner(inner.right_bottom(), 0.0));
    points.extend(corner(inner.left_bottom(), 90.0));
    points.extend(corner(inner.left_top(), 180.0));
    let stroke = Stroke::new(2.0, color);
    ui.painter()
        .extend(Shape::dashed_line(&points, stroke, 6.0, 4.0));
}
