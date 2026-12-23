//! What the system's title bar and borders would do: moving, resizing and closing a window.

use eframe::egui::viewport::ResizeDirection;
use eframe::egui::{
    Context, CornerRadius, CursorIcon, Key, PointerButton, Popup, Rect, Sense, Ui, Vec2,
    ViewportBuilder, ViewportCommand, pos2, vec2,
};

use crate::theme::Theme;

/// From the design.
const RADIUS: u8 = 4;
/// How far from the edge the pointer still resizes the window.
const EDGE: f32 = 5.0;
const CORNER: f32 = 12.0;

/// A window without a title bar and borders. The app draws its rounded corners.
pub fn floating(builder: ViewportBuilder) -> ViewportBuilder {
    builder.with_decorations(false).with_transparent(true)
}

/// Fills the window. Dragging it anywhere that doesn't react to drags moves the window, so
/// call this before showing anything else.
pub fn background(ui: &Ui) {
    let window = ui.max_rect();
    let theme = Theme::of(ui.ctx());
    ui.painter().rect_filled(window, RADIUS, theme.window);
    // Without sensing clicks as well, pressing a button would already start a drag.
    let response = ui.interact(
        window,
        ui.scope_id().with("window-background"),
        Sense::click_and_drag(),
    );
    if response.drag_started_by(PointerButton::Primary) {
        ui.send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

/// Lets the user resize the window at its edges. Call this after showing everything else.
pub fn resize_edges(ui: &Ui) {
    use ResizeDirection::*;
    let window = ui.ctx().content_rect();
    let (left, right) = (window.left(), window.right());
    let (top, bottom) = (window.top(), window.bottom());
    let strip = |x1, y1, x2, y2| Rect::from_min_max(pos2(x1, y1), pos2(x2, y2));
    let strips = [
        (North, strip(left, top, right, top + EDGE)),
        (South, strip(left, bottom - EDGE, right, bottom)),
        (West, strip(left, top, left + EDGE, bottom)),
        (East, strip(right - EDGE, top, right, bottom)),
    ];
    for (index, (direction, rect)) in strips.into_iter().enumerate() {
        let id = ui.scope_id().with(("window-edge", index));
        let response = ui.interact(rect, id, Sense::drag());
        let pointer = response.interact_pointer_pos().or(response.hover_pos());
        let Some(pointer) = pointer else { continue };
        let (near_left, near_right) = (pointer.x < left + CORNER, pointer.x > right - CORNER);
        let (near_top, near_bottom) = (pointer.y < top + CORNER, pointer.y > bottom - CORNER);
        let (direction, cursor) = match (near_left, near_right, near_top, near_bottom) {
            (true, _, true, _) => (NorthWest, CursorIcon::ResizeNwSe),
            (_, true, _, true) => (SouthEast, CursorIcon::ResizeNwSe),
            (_, true, true, _) => (NorthEast, CursorIcon::ResizeNeSw),
            (true, _, _, true) => (SouthWest, CursorIcon::ResizeNeSw),
            _ if matches!(direction, North | South) => (direction, CursorIcon::ResizeVertical),
            _ => (direction, CursorIcon::ResizeHorizontal),
        };
        ui.set_cursor_icon(cursor);
        if response.drag_started_by(PointerButton::Primary) {
            ui.send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
}

/// The grip in the bottom right corner of the window, which resizes it when dragged. Call this
/// after [`resize_edges`], which would cover it otherwise.
pub fn expander(ui: &Ui) {
    const SIZE: Vec2 = Vec2::splat(14.0);
    const SQUARE: Vec2 = Vec2::splat(6.0);
    let window = ui.ctx().content_rect();
    let rect = Rect::from_min_max(window.max - SIZE, window.max);
    let response = ui
        .interact(rect, ui.scope_id().with("expander"), Sense::drag())
        .on_hover_and_drag_cursor(CursorIcon::ResizeNwSe);
    if response.drag_started_by(PointerButton::Primary) {
        ui.send_viewport_cmd(ViewportCommand::BeginResize(ResizeDirection::SouthEast));
    }

    let theme = Theme::of(ui.ctx());
    let color = theme.interactive(theme.grip, &response);
    let corner = CornerRadius {
        se: RADIUS,
        ..CornerRadius::ZERO
    };
    for (offset, corners) in [
        (vec2(8.0, 0.0), CornerRadius::ZERO),
        (vec2(0.0, 8.0), CornerRadius::ZERO),
        (vec2(8.0, 8.0), corner),
    ] {
        let square = Rect::from_min_size(rect.min + offset, SQUARE);
        ui.painter().rect_filled(square, corners, color);
    }
}

/// Notices when Esc is meant for the window, and not for a menu or text field in it.
#[derive(Default)]
pub struct EscapeKey {
    /// Whether a menu or text field was in use at the end of the last frame. In this one,
    /// egui may have closed it already.
    in_use: bool,
}

impl EscapeKey {
    pub fn pressed(&self, ctx: &Context) -> bool {
        !self.in_use && ctx.input(|input| input.key_pressed(Key::Escape))
    }

    /// Call this at the end of each frame.
    pub fn update(&mut self, ctx: &Context) {
        self.in_use = Popup::is_any_open(ctx) || ctx.text_edit_focused();
    }
}
