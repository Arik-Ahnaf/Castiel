//! The meme preview: showing the layers, and moving them with the pointer.

use eframe::egui::text::{CCursorRange, LayoutJob};
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{
    Align, Color32, CursorIcon, Frame, Id, Key, Painter, PointerButton, Popup, Pos2, Rect, Sense,
    Shape, Stroke, StrokeKind, TextBuffer, TextEdit, Ui, Vec2, vec2,
};
use eframe::emath::Rot2;

use super::document::{TextLayer, drawn_rect};
use super::render::{View, horizontal_align, paint_layer, text_box_size};
use super::{Editor, Layer, LayerId, LayerKind, Tool, layer_menu};
use crate::fonts::FontChoice;
use crate::icons::Icon;
use crate::theme::Theme;

/// How far from a corner the pointer still grabs its handle.
const HANDLE_REACH: f32 = 8.0;
/// Outside the handle, up to this far from the corner, the pointer rotates.
const ROTATE_REACH: f32 = 20.0;
/// How far from a side of a shape or text box the pointer still grabs it.
const SIDE_REACH: f32 = 5.0;
/// How far the round handle that rotates a shape or text box is above it.
const ROTATE_HANDLE_GAP: f32 = 22.0;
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
    /// Scales an image.
    Resize {
        corner: usize,
    },
    /// Draws a new shape.
    Draw,
    /// Moves sides of a shape or text box, see [`Layer::stretch`].
    Stretch {
        sides: Vec2,
    },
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
        handle_pointer(editor, ui, &response, view, fit);
    }

    let Some(document) = &mut editor.document else {
        return;
    };
    // The sizes also depend on the size of the window, which is nothing to undo.
    let unchanged = editor.history.is_current(Some(document));
    document.fit_text_boxes(|text, width| text_box_size(ui.painter(), text, width, fit));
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
    let typing = editor.editing.is_some();
    if let Some(layer) = editor.selected_layer_mut().filter(|layer| layer.visible) {
        paint_selection(&preview, layer, view, typing);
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

/// `fit` is the view that the text boxes are measured in.
fn handle_pointer(
    editor: &mut Editor,
    ui: &Ui,
    response: &eframe::egui::Response,
    view: View,
    fit: View,
) {
    let Some(document) = &editor.document else {
        return;
    };

    let drawing = editor.tool == Tool::Shape;
    let canvas = Rect::from_min_size(Pos2::ZERO, document.size);
    let press = ui.input(|input| input.pointer.press_origin());
    let press = press.filter(|_| response.drag_started_by(PointerButton::Primary));
    if drawing {
        // A click that closes a menu or the color picker adds nothing.
        let click = response
            .interact_pointer_pos()
            .filter(|_| response.clicked() && !Popup::is_any_open(ui.ctx()));
        if let Some(pointer) = press.or(click) {
            let start = view.to_canvas(pointer);
            let kind = grabbed_shape(editor, view, pointer);
            if kind.is_none() && canvas.contains(start) {
                let rect = if press.is_some() {
                    drawn_rect(start, start, false)
                } else {
                    document.new_shape_rect(start)
                };
                editor.add_shape(rect);
            }
            let layer = editor.selected_layer_mut().map(|layer| layer.clone());
            let kind = kind.or(canvas.contains(start).then_some(DragKind::Draw));
            if press.is_some()
                && let (Some(layer), Some(kind)) = (layer, kind)
            {
                editor.drag = Some(Drag { kind, layer, start });
            }
        }
    } else if let Some(origin) = press {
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

    if (response.clicked() && !drawing) || response.secondary_clicked() {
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
        editor.select_all = false;
    }

    if let Some(drag) = &editor.drag {
        if let (Some(pointer), Some(layer)) = (
            response.interact_pointer_pos(),
            editor
                .document
                .as_mut()
                .and_then(|document| document.layer_mut(drag.layer.id)),
        ) {
            let even = ui.input(|input| input.modifiers.shift);
            drag.update(layer, view.to_canvas(pointer), even, |text, width| {
                text_box_size(ui.painter(), text, width, fit)
            });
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
    /// `even` keeps the proportions of a shape. `needed` is the size of a text when it wraps
    /// at a width.
    fn update(
        &self,
        layer: &mut Layer,
        pointer: Pos2,
        even: bool,
        needed: impl Fn(&TextLayer, f32) -> Vec2,
    ) {
        *layer = self.layer.clone();
        match self.kind {
            DragKind::Move => layer.rect = layer.rect.translate(pointer - self.start),
            DragKind::Resize { corner } => {
                // Keep the distance between the pointer and the corner it grabbed.
                let offset = layer.corners()[corner] - self.start;
                layer.resize(corner, pointer + offset);
            }
            DragKind::Draw => layer.rect = drawn_rect(self.start, pointer, even),
            DragKind::Stretch { sides } => {
                let corner = CORNERS.iter().position(|&corner| corner == sides);
                if even
                    && matches!(layer.kind, LayerKind::Shape(_))
                    && let Some(corner) = corner
                {
                    let offset = layer.corners()[corner] - self.start;
                    layer.resize(corner, pointer + offset);
                } else {
                    layer.stretch(sides, pointer - self.start, needed);
                }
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
        return Some(corner_drag(layer, corner));
    }
    if can_stretch(layer) {
        if rotate_handle(layer, view).distance(pointer) <= HANDLE_REACH {
            return Some(DragKind::Rotate);
        }
        if let Some(sides) = side_at(layer, view, canvas_point) {
            return Some(DragKind::Stretch { sides });
        }
    }
    if distance <= ROTATE_REACH && !layer.contains(canvas_point) {
        Some(DragKind::Rotate)
    } else {
        None
    }
}

/// The sides that meet at each corner, clockwise from the top left. See [`Layer::stretch`].
const CORNERS: [Vec2; 4] = [
    vec2(-1.0, -1.0),
    vec2(1.0, -1.0),
    vec2(1.0, 1.0),
    vec2(-1.0, 1.0),
];

/// Whether the sides of a layer can be moved on their own. Such a layer also has a handle to
/// rotate it.
fn can_stretch(layer: &Layer) -> bool {
    !matches!(layer.kind, LayerKind::Image(_))
}

/// What the shape tool does with the selected shape at a point on the screen. Everywhere else,
/// it draws another one.
fn grabbed_shape(editor: &Editor, view: View, pointer: Pos2) -> Option<DragKind> {
    let layer = editor.document.as_ref()?.layer(editor.selected?)?;
    if !matches!(layer.kind, LayerKind::Shape(_)) || layer.locked || !layer.visible {
        return None;
    }
    handle_at(layer, view, pointer).or_else(|| {
        let hit = layer.hit(view.to_canvas(pointer));
        hit.then_some(DragKind::Move)
    })
}

/// What dragging a corner of a layer does.
fn corner_drag(layer: &Layer, corner: usize) -> DragKind {
    match layer.kind {
        LayerKind::Image(_) => DragKind::Resize { corner },
        LayerKind::Text(_) | LayerKind::Shape(_) => DragKind::Stretch {
            sides: CORNERS[corner],
        },
    }
}

/// The side of a shape or text box at a point on the canvas, as in [`Layer::stretch`].
fn side_at(layer: &Layer, view: View, point: Pos2) -> Option<Vec2> {
    let from_center = layer.to_local(point) - layer.rect.center();
    // How far the point is outside the box in each direction, on the screen.
    let outside = (from_center.abs() - layer.rect.size() / 2.0) * view.scale;
    // Leave room to grab the middle of a small box.
    let inside = (layer.rect.size() * view.scale / 4.0).min(Vec2::splat(SIDE_REACH));
    if outside.max_elem() > SIDE_REACH {
        None
    } else if outside.x >= -inside.x && outside.x >= outside.y {
        Some(vec2(from_center.x.signum(), 0.0))
    } else if outside.y >= -inside.y {
        Some(vec2(0.0, from_center.y.signum()))
    } else {
        None
    }
}

/// Where the handle that rotates a shape or text box is on the screen.
fn rotate_handle(layer: &Layer, view: View) -> Pos2 {
    let [top_left, top_right, ..] = layer.corners();
    let top = view.to_screen(top_left.lerp(top_right, 0.5));
    top + Rot2::from_angle(layer.radians()) * vec2(0.0, -ROTATE_HANDLE_GAP)
}

/// What dragging a layer by its body does, away from its handles.
fn body_drag(tool: Tool, layer: &Layer, point: Pos2) -> DragKind {
    if tool == Tool::Resize {
        corner_drag(layer, nearest_corner(layer, point))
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
    } else if editor.tool == Tool::Shape {
        let Some(kind) = grabbed_shape(editor, view, pointer) else {
            let canvas = Rect::from_min_size(Pos2::ZERO, document.size);
            let draws = canvas.contains(view.to_canvas(pointer));
            return draws.then_some(CursorIcon::Crosshair);
        };
        (document.layer(editor.selected?)?, kind)
    } else {
        let selected = editor.selected.and_then(|id| document.layer(id))?;
        let kind = handle_at(selected, view, pointer).or_else(|| {
            let point = view.to_canvas(pointer);
            selected
                .hit(point)
                .then(|| body_drag(editor.tool, selected, point))
        })?;
        (selected, kind)
    };
    if layer.locked {
        return None;
    }
    Some(match kind {
        DragKind::Move => CursorIcon::Move,
        DragKind::Draw => CursorIcon::Crosshair,
        DragKind::Rotate => CursorIcon::Alias,
        DragKind::Resize { corner } => {
            diagonal_cursor(layer.corners()[corner] - layer.rect.center())
        }
        DragKind::Stretch { sides } => {
            let rotation = Rot2::from_angle(layer.radians());
            if sides.x != 0.0 && sides.y != 0.0 {
                diagonal_cursor(rotation * (sides * layer.rect.size()))
            } else {
                // The nearest of the four directions.
                let degrees = (rotation * sides).angle().to_degrees().rem_euclid(180.0);
                match (degrees / 45.0).round() as u8 {
                    1 => CursorIcon::ResizeNwSe,
                    2 => CursorIcon::ResizeVertical,
                    3 => CursorIcon::ResizeNeSw,
                    _ => CursorIcon::ResizeHorizontal,
                }
            }
        }
    })
}

fn diagonal_cursor(diagonal: Vec2) -> CursorIcon {
    if diagonal.x * diagonal.y > 0.0 {
        CursorIcon::ResizeNwSe
    } else {
        CursorIcon::ResizeNeSw
    }
}

fn paint_selection(painter: &Painter, layer: &Layer, view: View, typing: bool) {
    let theme = Theme::of(painter.ctx());
    let stroke = Stroke::new(2.0, theme.selection);
    if typing && layer.rotation != 0.0 {
        // The field for typing can't be rotated.
        painter.rect_stroke(view.rect(layer.rect), 0, stroke, StrokeKind::Middle);
        return;
    }
    let corners = layer.corners().map(|corner| view.to_screen(corner));
    painter.add(Shape::closed_line(corners.to_vec(), stroke));
    if layer.locked {
        return;
    }
    if can_stretch(layer) && !typing {
        let handle = rotate_handle(layer, view);
        let top = corners[0].lerp(corners[1], 0.5);
        painter.line_segment([top, handle], stroke);
        painter.circle(handle, 5.0, theme.handle, stroke);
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
    let select_all = std::mem::take(&mut editor.select_all);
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
    // A box that fits its text only wraps at its largest width. The letters have other widths
    // here than on the canvas, so they would sometimes wrap in the box.
    let wrap_width = text.fit_width.unwrap_or(layer.rect.width()) * view.scale;
    let font = text.font.id(size);
    let align = horizontal_align(text.align);
    let mut layouter = |ui: &Ui, text: &dyn TextBuffer, _: f32| {
        let text = text.as_str().to_owned();
        let mut job = LayoutJob::simple(text, font.clone(), theme.selection, wrap_width);
        job.halign = align;
        ui.painter().layout_job(job)
    };
    let output = ui.scope(|ui| {
        ui.set_clip_rect(area);
        ui.painter().rect_filled(rect, 0, theme.handle);
        // The field covers the user's image, so it keeps its colors in every theme.
        ui.visuals_mut().text_cursor.stroke.color = theme.selection;
        ui.put(
            rect,
            TextEdit::multiline(&mut text.text)
                .id(field_id)
                .font(font.clone())
                .layouter(&mut layouter)
                .align(eframe::egui::Align2([align, Align::Center]))
                .desired_rows(1)
                .desired_width(rect.width())
                .frame(Frame::NONE),
        )
    });
    let response = output.inner;
    if started {
        response.request_focus();
        // The field drops a selection from before it has the focus.
        if select_all && let Some(mut state) = TextEditState::load(ui.ctx(), field_id) {
            let all = CCursorRange::select_all_str(&text.text);
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), field_id);
        }
        ui.ctx().request_repaint();
    } else if !response.has_focus() || ui.input(|input| input.key_pressed(Key::Escape)) {
        editor.editing = None;
    }
}
