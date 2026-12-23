//! The meme preview: painting the layers, and moving them with the pointer.

use std::sync::Arc;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    Align, Color32, CursorIcon, Frame, Galley, Id, Image, Key, Painter, PointerButton, Pos2, Rect,
    Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, Vec2, pos2, vec2,
};
use eframe::epaint::TextShape;

use super::document::{ImageLayer, TextAlign, TextLayer, rotate};
use super::{Editor, Layer, LayerId, LayerKind, Tool, layer_menu};
use crate::fonts::FontChoice;
use crate::icons::Icon;
use crate::theme::Theme;

/// How far from a corner the pointer still grabs its handle.
const HANDLE_REACH: f32 = 8.0;
/// Outside the handle, up to this far from the corner, the pointer rotates.
const ROTATE_REACH: f32 = 20.0;
const TEXT_CURSOR_SIZE: f32 = 26.0;

/// What the pointer is doing to the selected layer.
pub struct Drag {
    kind: DragKind,
    /// The layer and the pointer, in canvas pixels, when the drag started.
    layer: Layer,
    start: Pos2,
}

#[derive(Clone, Copy, PartialEq)]
enum DragKind {
    Move,
    Resize { corner: usize },
    Rotate,
}

/// Converts between canvas pixels and the screen.
#[derive(Clone, Copy)]
struct View {
    origin: Pos2,
    scale: f32,
}

impl View {
    fn fit(canvas: Vec2, region: Rect) -> Self {
        let scale = (region.size() / canvas).min_elem().max(0.01);
        Self {
            origin: region.center() - canvas * scale / 2.0,
            scale,
        }
    }

    fn to_screen(self, point: Pos2) -> Pos2 {
        self.origin + point.to_vec2() * self.scale
    }

    fn to_canvas(self, point: Pos2) -> Pos2 {
        ((point - self.origin) / self.scale).to_pos2()
    }

    fn rect(self, rect: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(rect.min), self.to_screen(rect.max))
    }
}

pub fn show(editor: &mut Editor, ui: &mut Ui, area: Rect, caption_font: FontChoice) {
    let Some(document) = &editor.document else {
        return;
    };
    // The space left between the docked panels and the buttons.
    let layers_width = if editor.layers_minimized { 40.0 } else { 130.0 };
    let region = Rect::from_min_max(
        area.min + vec2(50.0, 60.0),
        area.max - vec2(layers_width + 10.0, 60.0),
    );
    let view = View::fit(document.size, region);
    let canvas = view.rect(Rect::from_min_size(Pos2::ZERO, document.size));

    let response = ui.interact(area, Id::unique("canvas"), Sense::click_and_drag());
    let placing_text = editor.tool == Tool::Text;
    if placing_text {
        let clicked = response.interact_pointer_pos();
        if let Some(pointer) = clicked.filter(|&pos| response.clicked() && canvas.contains(pos)) {
            editor.add_text(caption_font, view.to_canvas(pointer));
        }
    } else {
        handle_pointer(editor, ui, &response, view);
    }

    let Some(document) = &mut editor.document else {
        return;
    };
    document.fit_text_boxes(|text, width| text_box_height(ui.painter(), text, width, view));
    ui.painter().rect_filled(canvas, 4, Color32::WHITE);
    let painter = ui.painter().with_clip_rect(canvas.intersect(area));
    for layer in document.layers() {
        if layer.visible && editor.editing != Some(layer.id) {
            paint_layer(ui, &painter, layer, view);
        }
    }

    let selected = editor.selected.and_then(|id| document.layer(id));
    let locked = selected.is_some_and(|layer| layer.locked);
    if let (Some(id), Some(action)) = (editor.selected, layer_menu(&response, locked)) {
        editor.apply(id, action);
    }
    if let Some(id) = editor.editing {
        edit_text(editor, ui, id, view);
    }
    if let Some(layer) = editor.selected_layer_mut().filter(|layer| layer.visible) {
        paint_selection(ui, layer, view);
    }
    if placing_text && let Some(pointer) = response.hover_pos().filter(|&pos| canvas.contains(pos))
    {
        paint_text_cursor(ui, pointer);
    }
}

/// Replaces the system cursor with the text tool's icon.
fn paint_text_cursor(ui: &Ui, pointer: Pos2) {
    let theme = Theme::of(ui.ctx());
    ui.set_cursor_icon(CursorIcon::None);
    let rect = Rect::from_center_size(pointer, Vec2::splat(TEXT_CURSOR_SIZE));
    // A light edge keeps it visible on dark images.
    for x in [-1.0, 0.0, 1.0] {
        for y in [-1.0, 0.0, 1.0] {
            Icon::ICursor.paint(ui, rect.translate(vec2(x, y)), theme.handle);
        }
    }
    Icon::ICursor.paint(ui, rect, theme.selection);
}

fn handle_pointer(editor: &mut Editor, ui: &Ui, response: &eframe::egui::Response, view: View) {
    let Some(document) = &editor.document else {
        return;
    };

    if response.drag_started_by(PointerButton::Primary)
        && let Some(origin) = ui.input(|input| input.pointer.press_origin())
    {
        let start = view.to_canvas(origin);
        let selected = editor.selected.and_then(|id| document.layer(id));
        // The handles of the selected layer win over whatever is below them.
        let on_handle = selected.and_then(|layer| Some((layer, handle_at(layer, view, origin)?)));
        let grabbed = on_handle.or_else(|| {
            let layer = document.layer(document.layer_at(start)?)?;
            Some((layer, body_drag(editor.tool, layer, start)))
        });
        let id = grabbed.map(|(layer, _)| layer.id);
        editor.drag = grabbed
            .filter(|(layer, _)| !layer.locked)
            .map(|(layer, kind)| Drag {
                kind,
                layer: layer.clone(),
                start,
            });
        editor.select(id);
    }

    if response.clicked() || response.secondary_clicked() {
        let hit = response
            .interact_pointer_pos()
            .and_then(|pointer| editor.document.as_ref()?.layer_at(view.to_canvas(pointer)));
        editor.select(hit);
    }
    if response.double_clicked()
        && let Some(layer) = editor.selected_layer_mut()
        && !layer.locked
        && matches!(layer.kind, LayerKind::Text(_))
    {
        editor.editing = editor.selected;
    }

    if let Some(drag) = &editor.drag {
        if let (Some(pointer), Some(layer)) = (
            response.interact_pointer_pos(),
            editor
                .document
                .as_mut()
                .and_then(|document| document.layer_mut(drag.layer.id)),
        ) {
            drag.update(layer, view.to_canvas(pointer));
        }
        if response.drag_stopped() {
            editor.drag = None;
        }
    }

    if let Some(cursor) = cursor(editor, response, view) {
        ui.set_cursor_icon(cursor);
    }
}

impl Drag {
    fn update(&self, layer: &mut Layer, pointer: Pos2) {
        *layer = self.layer.clone();
        match self.kind {
            DragKind::Move => layer.rect = layer.rect.translate(pointer - self.start),
            DragKind::Resize { corner } => {
                // Keep the distance between the pointer and the corner it grabbed.
                let offset = layer.corners()[corner] - self.start;
                layer.resize(corner, pointer + offset);
            }
            DragKind::Rotate => {
                let center = layer.rect.center();
                let turned = (pointer - center).angle() - (self.start - center).angle();
                let degrees = (layer.rotation + turned.to_degrees()).rem_euclid(360.0);
                layer.rotation = if degrees > 180.0 {
                    degrees - 360.0
                } else {
                    degrees
                };
            }
        }
    }
}

/// The handle of `layer` at a point on the screen.
fn handle_at(layer: &Layer, view: View, pointer: Pos2) -> Option<DragKind> {
    if !layer.visible {
        return None;
    }
    let canvas_point = view.to_canvas(pointer);
    let corner = nearest_corner(layer, canvas_point);
    let distance = view.to_screen(layer.corners()[corner]).distance(pointer);
    if distance <= HANDLE_REACH {
        Some(DragKind::Resize { corner })
    } else if distance <= ROTATE_REACH && !layer.contains(canvas_point) {
        Some(DragKind::Rotate)
    } else {
        None
    }
}

/// What dragging a layer by its body does, away from its handles.
fn body_drag(tool: Tool, layer: &Layer, point: Pos2) -> DragKind {
    if tool == Tool::Resize {
        DragKind::Resize {
            corner: nearest_corner(layer, point),
        }
    } else {
        DragKind::Move
    }
}

fn nearest_corner(layer: &Layer, point: Pos2) -> usize {
    let corners = layer.corners();
    (0..4)
        .min_by(|&a, &b| {
            corners[a]
                .distance_sq(point)
                .total_cmp(&corners[b].distance_sq(point))
        })
        .unwrap_or(0)
}

fn cursor(editor: &Editor, response: &eframe::egui::Response, view: View) -> Option<CursorIcon> {
    let pointer = response.hover_pos()?;
    let document = editor.document.as_ref()?;
    let (layer, kind) = if let Some(drag) = &editor.drag {
        (document.layer(drag.layer.id)?, drag.kind)
    } else {
        let selected = editor.selected.and_then(|id| document.layer(id))?;
        let kind = handle_at(selected, view, pointer).or_else(|| {
            let point = view.to_canvas(pointer);
            selected
                .contains(point)
                .then(|| body_drag(editor.tool, selected, point))
        })?;
        (selected, kind)
    };
    if layer.locked {
        return None;
    }
    Some(match kind {
        DragKind::Move => CursorIcon::Move,
        DragKind::Rotate => CursorIcon::Alias,
        DragKind::Resize { corner } => {
            let diagonal = layer.corners()[corner] - layer.rect.center();
            if diagonal.x * diagonal.y > 0.0 {
                CursorIcon::ResizeNwSe
            } else {
                CursorIcon::ResizeNeSw
            }
        }
    })
}

fn paint_layer(ui: &Ui, painter: &Painter, layer: &Layer, view: View) {
    let mut painter = painter.clone();
    painter.multiply_opacity(layer.opacity / 100.0);
    match &layer.kind {
        LayerKind::Text(text) => paint_text(&painter, layer, text, view),
        LayerKind::Image(image) => paint_image(ui, &painter, layer, image, view),
    }
}

fn paint_image(ui: &Ui, painter: &Painter, layer: &Layer, image: &ImageLayer, view: View) {
    let rect = view.rect(layer.rect);
    let mut uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    if image.flip_horizontal {
        std::mem::swap(&mut uv.min.x, &mut uv.max.x);
    }
    if image.flip_vertical {
        std::mem::swap(&mut uv.min.y, &mut uv.max.y);
    }
    let texture = Image::from_bytes(image.uri, image.bytes).load_for_size(ui.ctx(), rect.size());
    if let Ok(texture) = texture
        && let Some(id) = texture.texture_id()
    {
        let mut mesh = eframe::egui::Mesh::with_texture(id);
        mesh.add_rect_with_uv(rect, uv, Color32::WHITE);
        mesh.rotate(
            eframe::emath::Rot2::from_angle(layer.radians()),
            rect.center(),
        );
        painter.add(Shape::mesh(mesh));
    }
}

fn paint_text(painter: &Painter, layer: &Layer, text: &TextLayer, view: View) {
    let rect = view.rect(layer.rect);
    let size = text.size * view.scale;
    let galley = layout_text(painter, text, size, rect.width());
    let x = match horizontal_align(text.align) {
        Align::Min => rect.left(),
        Align::Center => rect.center().x,
        Align::Max => rect.right(),
    };
    let top_left = pos2(x, rect.center().y - galley.size().y / 2.0);

    let stamp = |offset: Vec2, color: Color32| {
        let mut shape = TextShape::new(
            rotate(top_left + offset, rect.center(), layer.radians()),
            galley.clone(),
            color,
        );
        shape.angle = layer.radians();
        painter.add(shape);
    };

    // egui can't stroke text, so the outline is made of copies around the fill.
    let boldness = if text.bold { size * 0.03 } else { 0.0 };
    let outline = text.outline_width * view.scale;
    if outline > 0.0 {
        const COPIES: usize = 24;
        for step in 0..COPIES {
            let angle = step as f32 / COPIES as f32 * std::f32::consts::TAU;
            stamp((outline + boldness) * Vec2::angled(angle), text.outline);
        }
    }
    if text.bold {
        for step in 0..8 {
            let angle = step as f32 / 8.0 * std::f32::consts::TAU;
            stamp(boldness * Vec2::angled(angle), text.fill);
        }
    }
    stamp(Vec2::ZERO, text.fill);
}

/// The height a text box needs for all its lines, in canvas pixels. Measures the text
/// at the size it is painted, so that the lines break in the same places.
fn text_box_height(painter: &Painter, text: &TextLayer, width: f32, view: View) -> f32 {
    let galley = layout_text(painter, text, text.size * view.scale, width * view.scale);
    let first_line = galley.rows.first().map_or(0.0, |row| row.height());
    TextLayer::line_box_height(text.size) + (galley.size().y - first_line) / view.scale
}

fn layout_text(painter: &Painter, text: &TextLayer, size: f32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(text.text.clone(), text_format(text, size));
    job.wrap.max_width = width;
    job.halign = horizontal_align(text.align);
    job.justify = text.align == TextAlign::Justify;
    painter.layout_job(job)
}

/// Where lines that aren't stretched go.
fn horizontal_align(align: TextAlign) -> Align {
    match align {
        TextAlign::Left | TextAlign::Justify => Align::Min,
        TextAlign::Center => Align::Center,
        TextAlign::Right => Align::Max,
    }
}

fn text_format(text: &TextLayer, size: f32) -> TextFormat {
    TextFormat {
        font_id: text.font.id(size),
        color: Color32::PLACEHOLDER,
        italics: text.italic,
        ..Default::default()
    }
}

fn paint_selection(ui: &Ui, layer: &Layer, view: View) {
    let theme = Theme::of(ui.ctx());
    let stroke = Stroke::new(2.0, theme.selection);
    let corners = layer.corners().map(|corner| view.to_screen(corner));
    ui.painter()
        .add(Shape::closed_line(corners.to_vec(), stroke));
    if layer.locked {
        return;
    }
    for corner in corners {
        ui.painter().rect(
            Rect::from_center_size(corner, Vec2::splat(8.0)),
            0,
            theme.handle,
            stroke,
            StrokeKind::Inside,
        );
    }
}

/// Puts a text field over the layer until it loses focus.
fn edit_text(editor: &mut Editor, ui: &mut Ui, id: LayerId, view: View) {
    let layer = editor.document.as_mut().and_then(|d| d.layer_mut(id));
    let Some(layer) = layer else {
        editor.editing = None;
        return;
    };
    let rect = view.rect(layer.rect);
    let LayerKind::Text(text) = &mut layer.kind else {
        editor.editing = None;
        return;
    };

    let theme = Theme::of(ui.ctx());
    let size = text.size * view.scale;
    let field_id = Id::unique(("edit-text", id));
    let started = ui.ctx().read_response(field_id).is_none();
    ui.painter().rect_filled(rect, 0, theme.handle);
    let output = ui.scope(|ui| {
        // The field covers the user's image, so it keeps its colors in every theme.
        ui.visuals_mut().override_text_color = Some(theme.selection);
        ui.visuals_mut().text_cursor.stroke.color = theme.selection;
        ui.put(
            rect,
            TextEdit::multiline(&mut text.text)
                .id(field_id)
                .font(text.font.id(size))
                .align(eframe::egui::Align2([
                    horizontal_align(text.align),
                    Align::Center,
                ]))
                .desired_rows(1)
                .desired_width(rect.width())
                .frame(Frame::NONE),
        )
    });
    let response = output.inner;
    if started {
        response.request_focus();
        ui.ctx().request_repaint();
    } else if !response.has_focus() || ui.input(|input| input.key_pressed(Key::Escape)) {
        editor.editing = None;
    }
}
