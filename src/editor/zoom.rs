//! Zooming in on the canvas. This only changes what the editor shows, never the meme.

use eframe::egui::{Context, CursorIcon, PointerButton, Pos2, Rect, Response, Vec2};

use super::render::View;

/// How far any canvas can be zoomed in, compared to the whole canvas being visible.
const MAX_LEVEL: f32 = 8.0;
/// Large canvases can be zoomed in further, until one canvas pixel is this large.
const MAX_SCALE: f32 = 4.0;
/// Scrolling by this many points zooms by a factor of e. One notch of a mouse wheel is 40.
const SCROLL_DISTANCE: f32 = 200.0;

pub struct Zoom {
    /// 1 shows the whole canvas.
    level: f32,
    /// The point in the middle of the view, as a fraction of the canvas.
    center: Vec2,
    /// The size of the canvas this belongs to. Another one is shown as a whole again.
    canvas: Vec2,
}

impl Default for Zoom {
    fn default() -> Self {
        Self {
            level: 1.0,
            center: Vec2::splat(0.5),
            canvas: Vec2::ZERO,
        }
    }
}

impl Zoom {
    /// Follows the mouse wheel and the middle mouse button, and returns what to show in
    /// `region`. The wheel only counts if the canvas is `hovered`.
    pub fn update(
        &mut self,
        canvas: Vec2,
        region: Rect,
        response: &Response,
        hovered: bool,
    ) -> View {
        if self.canvas != canvas {
            *self = Self {
                canvas,
                ..Self::default()
            };
        }
        // egui may lay out a frame twice, with the same input.
        if response.ctx.current_pass_index() == 0 {
            if response.dragged_by(PointerButton::Middle) {
                let shown = canvas * self.view(region).scale;
                self.center -= response.drag_delta() / shown;
            }
            let factor = scrolled(&response.ctx);
            if hovered
                && factor != 1.0
                && let Some(pointer) = response.ctx.pointer_latest_pos()
            {
                self.zoom_at(pointer, factor, region);
            }
        }
        if response.dragged_by(PointerButton::Middle) {
            response.ctx.set_cursor_icon(CursorIcon::Grabbing);
        }
        self.view(region)
    }

    /// Zooms while the canvas stays in place below `pointer`.
    fn zoom_at(&mut self, pointer: Pos2, factor: f32, region: Rect) {
        let point = self.view(region).to_canvas(pointer).to_vec2() / self.canvas;
        self.level *= factor;
        // Limits the level, which the center depends on.
        let shown = self.canvas * self.view(region).scale;
        self.center = point - (pointer - region.center()) / shown;
    }

    fn view(&mut self, region: Rect) -> View {
        let fit = View::fit(self.canvas, region);
        self.level = self
            .level
            .clamp(1.0, (MAX_SCALE / fit.scale).max(MAX_LEVEL));
        // Leave no space beside the canvas that it could fill.
        let visible = region.size() / (self.canvas * fit.scale * self.level);
        let margin = (visible / 2.0).min(Vec2::splat(0.5));
        self.center = self.center.clamp(margin, Vec2::splat(1.0) - margin);
        View::zoomed(self.canvas, region, self.level, self.center)
    }
}

/// How much to zoom in this frame. Scrolling with Ctrl and pinching a touchpad count too.
fn scrolled(ctx: &Context) -> f32 {
    ctx.input(|input| (input.smooth_scroll_delta().y / SCROLL_DISTANCE).exp() * input.zoom_delta())
}
