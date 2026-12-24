//! The meme preview: showing the layers, and moving them with the pointer.

use eframe::egui::text_edit::TextEditState;
use eframe::egui::{
    Align, Color32, CursorIcon, Frame, Id, Key, Painter, PointerButton, Pos2, Rect, Sense, Shape,
    Stroke, StrokeKind, TextEdit, Ui, Vec2, vec2,
};

use super::render::{View, horizontal_align, paint_layer, text_box_height};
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
    let fit = View::fit(document.size, region);
    let response = ui.interact(area, Id::unique("canvas"), Sense::click_and_drag());
    // The field for typing covers the canvas.
    let field = editor.editing.map(text_field_id);
    let field = field.and_then(|id| ui.ctx().read_response(id));
    let hovered = response.hovered() || field.is_some_and(|field| field.hovered());
    let view = editor
        .zoom
        .update(document.size, region, &response, hovered);
    let canvas = view.rect(Rect::from_min_size(Pos2::ZERO, document.size));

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
    // The heights also depend on the size of the window, which is nothing to undo.
    let unchanged = editor.history.is_current(Some(document));
    document.fit_text_boxes(|text, width| text_box_height(ui.painter(), text, width, fit));
    if unchanged {
        editor.history.absorb(Some(document));
    }
    // A canvas that is zoomed in reaches below the panels, but not out of the preview.
    let preview = ui.painter().with_clip_rect(area);
    preview.rect_filled(canvas, 4, Color32::WHITE);
    let painter = preview.with_clip_rect(canvas.intersect(area));
    for layer in document.layers() {
        if layer.visible && editor.editing != Some(layer.id) {
            // An image that is still loading asks for another frame by itself.
            let _ = paint_layer(&painter, layer, view);
        }
    }

    let selected = editor.selected.and_then(|id| document.layer(id));
    let locked = selected.is_some_and(|layer| layer.locked);
    if let (Some(id), Some(action)) = (editor.selected, layer_menu(&response, locked)) {
        editor.apply(id, action);
    }
    if let Some(id) = editor.editing {
        edit_text(editor, ui, area, id, view);
    }
    if let Some(layer) = editor.selected_layer_mut().filter(|layer| layer.visible) {
        paint_selection(&preview, layer, view);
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

fn paint_selection(painter: &Painter, layer: &Layer, view: View) {
    let theme = Theme::of(painter.ctx());
    let stroke = Stroke::new(2.0, theme.selection);
    let corners = layer.corners().map(|corner| view.to_screen(corner));
    painter.add(Shape::closed_line(corners.to_vec(), stroke));
    if layer.locked {
        return;
    }
    for corner in corners {
        painter.rect(
            Rect::from_center_size(corner, Vec2::splat(8.0)),
            0,
            theme.handle,
            stroke,
            StrokeKind::Inside,
        );
    }
}

fn text_field_id(layer: LayerId) -> Id {
    Id::unique(("edit-text", layer))
}

/// Puts a text field over the layer until it loses focus.
fn edit_text(editor: &mut Editor, ui: &mut Ui, area: Rect, id: LayerId, view: View) {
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
    let size = view.text_field_size(text.size, ui.pixels_per_point());
    let field_id = text_field_id(id);
    let started = ui.ctx().read_response(field_id).is_none();
    if started {
        // The field has its own undo, which must not bring back text from the last time.
        TextEditState::default().store(ui.ctx(), field_id);
    }
    let output = ui.scope(|ui| {
        ui.set_clip_rect(area);
        ui.painter().rect_filled(rect, 0, theme.handle);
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
