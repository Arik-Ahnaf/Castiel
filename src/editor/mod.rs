//! The editor page.

mod canvas;
mod document;
mod history;
mod layers;
mod picture;
mod raster;
mod render;
mod shape;
mod toolbar;
mod tools;
mod zoom;

use std::sync::Arc;

use eframe::egui::{
    Align2, Context, CursorIcon, Event, FontId, Id, Key, Modifiers, Popup, Pos2, Rect, Role, Sense,
    Ui, Vec2, WidgetInfo, pos2, vec2,
};

use crate::components::{Button, context_menu, menu_divider, menu_item, text_size};
use crate::fonts::FontChoice;
use crate::icons::Icon;
use crate::theme::Theme;

use shape::NextShape;

use history::{History, Version};
use zoom::Zoom;

use document::ImageSource;
pub use document::{CanvasAlign, Document, Layer, LayerAction, LayerId, LayerKind, TextAlign};
pub use picture::{Picture, PictureError, check_size};
pub use render::Snapshot;
pub use shape::{ShapeKind, ShapeStyle};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    /// Click to select a layer, drag to move it, drag its handles to resize it.
    #[default]
    Select,
    /// Drag anywhere on a layer to resize it.
    Resize,
    /// Click on the canvas to add text there.
    Text,
    /// Drag on the canvas to draw a shape, or click to add a small one.
    Shape,
}

impl Tool {
    /// Whether it adds layers to the canvas, until Esc is pressed.
    pub fn adds_layers(self) -> bool {
        matches!(self, Self::Text | Self::Shape)
    }
}

/// What the app has to do after a click in the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorAction {
    PickImage,
    Output(OutputAction),
}

/// What to do with the finished image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputAction {
    Copy,
    Export,
}

#[derive(Default)]
pub struct Editor {
    /// `None` until the first image is added, and after the last layer is deleted.
    pub document: Option<Document>,
    pub selected: Option<LayerId>,
    pub tool: Tool,
    pub layers_minimized: bool,
    /// The alignments used last, which the toolbar offers first.
    last_text_align: TextAlign,
    last_canvas_align: CanvasAlign,
    /// What the next shape looks like.
    next_shape: NextShape,
    /// The text layer being typed in.
    editing: Option<LayerId>,
    /// Whether to select all of its text when the typing starts.
    select_all: bool,
    drag: Option<canvas::Drag>,
    zoom: Zoom,
    history: History,
    copied: Option<CopiedLayer>,
}

/// A layer that was cut or copied. The system's clipboard gets its text or image, so that it
/// can be pasted in other apps. Pasting that here brings back the whole layer, unless
/// something else was copied since.
struct CopiedLayer {
    layer: Layer,
    /// The size of the canvas it was on.
    canvas: Vec2,
}

impl CopiedLayer {
    fn picture(&self) -> Option<&Arc<Picture>> {
        match &self.layer.kind {
            LayerKind::Image(image) => match &image.source {
                ImageSource::Picture(picture) => Some(picture),
                ImageSource::Bundled { .. } => None,
            },
            LayerKind::Text(_) | LayerKind::Shape(_) => None,
        }
    }

    /// The text on the clipboard. The sample image, empty texts, and shapes use
    /// their name.
    fn text(&self) -> Option<&str> {
        match &self.layer.kind {
            LayerKind::Text(text) if !text.text.trim().is_empty() => Some(&text.text),
            _ if self.picture().is_some() => None,
            _ => Some(&self.layer.name),
        }
    }
}

impl Editor {
    pub fn demo() -> Self {
        Self::open(Document::demo())
    }

    /// Starts with a document, which can't be undone.
    pub fn open(document: Document) -> Self {
        let selected = document.layers().last().map(|layer| layer.id);
        Self {
            history: History::new(Some(document.clone()), selected),
            selected,
            document: Some(document),
            ..Default::default()
        }
    }

    /// Adds an image in front and selects it. The first one sets the size of the canvas.
    pub fn add_image(&mut self, picture: Picture) {
        let document = self
            .document
            .get_or_insert_with(|| Document::new(picture.size()));
        let id = document.add_image(Arc::new(picture));
        self.tool = Tool::Select;
        self.drag = None;
        self.select(Some(id));
    }

    /// Starts over without an image. Can be undone.
    pub fn clear(&mut self) {
        self.document = None;
        self.tool = Tool::Select;
        self.drag = None;
        self.select(None);
    }

    /// Copies the selected layer. Returns whether there is one.
    pub fn copy(&mut self, ctx: &Context) -> bool {
        let Some(document) = &self.document else {
            return false;
        };
        let Some(layer) = self.selected.and_then(|id| document.layer(id)) else {
            return false;
        };
        let copied = CopiedLayer {
            layer: layer.clone(),
            canvas: document.size,
        };
        if let Some(picture) = copied.picture() {
            ctx.copy_image(picture.image().clone());
        } else if let Some(text) = copied.text() {
            ctx.copy_text(text.to_owned());
        }
        self.copied = Some(copied);
        true
    }

    pub fn cut(&mut self, ctx: &Context) {
        if self.copy(ctx) {
            self.delete();
        }
    }

    /// Deletes the selected layer.
    pub fn delete(&mut self) {
        if let Some(id) = self.selected {
            self.apply(id, LayerAction::Delete);
        }
    }

    /// The text that stands for the copied layer on the clipboard.
    pub fn copied_text(&self) -> Option<&str> {
        self.copied.as_ref()?.text()
    }

    /// Adds the layer that was copied last, and selects it.
    pub fn paste_layer(&mut self) {
        let Some(copied) = &self.copied else {
            return;
        };
        let document = self
            .document
            .get_or_insert_with(|| Document::new(copied.canvas));
        let id = document.paste(&copied.layer);
        self.tool = Tool::Select;
        self.drag = None;
        self.select(Some(id));
    }

    /// Adds an image from the clipboard, or the copied layer that it came from.
    pub fn paste_image(&mut self, picture: Picture) {
        let copied = self.copied.as_ref().and_then(CopiedLayer::picture);
        // Without a canvas, the image sets its size.
        if self.document.is_some() && copied.is_some_and(|it| it.looks_like(&picture)) {
            self.paste_layer();
        } else {
            self.add_image(picture);
        }
    }

    /// Lets go of the layer that is being dragged.
    pub fn stop_drag(&mut self) {
        self.drag = None;
    }

    /// Shows the editor in `area`, the green preview panel. `can_drop` says whether files
    /// can be dropped on the window.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        caption_font: FontChoice,
        can_drop: bool,
    ) -> Option<EditorAction> {
        let theme = Theme::of(ui.ctx());
        ui.painter().rect_filled(area, 4, theme.panel);

        self.handle_keys(ui);

        let mut action = None;
        if self.document.is_some() {
            canvas::show(self, ui, area, caption_font);
        } else {
            self.zoom = Zoom::default();
            // The panels, shown later, keep their clicks.
            let canvas = ui
                .interact(area, Id::unique("canvas"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            canvas.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Add an image"));
            if canvas.clicked() {
                action = Some(EditorAction::PickImage);
            }
            // Centered between the two side panels, slightly above the middle.
            let shift = if self.layers_minimized { 0.0 } else { 45.0 };
            let center = pos2(area.center().x - shift, area.center().y - 13.0);
            ui.painter().text(
                center,
                Align2::CENTER_CENTER,
                if can_drop {
                    "Paste or drag image"
                } else {
                    "Paste or click to add"
                },
                FontId::proportional(text_size::HUGE),
                theme.ink,
            );
        }

        toolbar::show(self, ui, area);
        tools::show(self, ui, area);
        layers::show(self, ui, area);

        let export = Rect::from_min_size(area.right_bottom() - vec2(90.0, 40.0), Button::SIZE);
        let copy = export.translate(vec2(-90.0, 0.0));
        let copy = ui
            .put(copy, Button::new("Copy"))
            .on_hover_text("Copy the image to the clipboard");
        let export = ui
            .put(export, Button::new("Export"))
            .on_hover_text("Save the image as a file");
        if copy.clicked() {
            action = Some(EditorAction::Output(OutputAction::Copy));
        } else if export.clicked() {
            action = Some(EditorAction::Output(OutputAction::Export));
        }

        if !is_changing(ui) {
            self.record();
        }
        action
    }

    /// Makes everything that changed since the last time one step for undo.
    fn record(&mut self) {
        self.history.record(self.document.as_ref(), self.selected);
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo() || !self.history.is_current(self.document.as_ref())
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo() && self.history.is_current(self.document.as_ref())
    }

    /// Takes back the last change.
    pub fn undo(&mut self) {
        // Maybe the last change is not finished, such as while an arrow key is held.
        self.record();
        if let Some(version) = self.history.undo() {
            self.restore(version);
        }
    }

    /// Brings back the change that was undone last.
    pub fn redo(&mut self) {
        self.record();
        if let Some(version) = self.history.redo() {
            self.restore(version);
        }
    }

    fn restore(&mut self, version: Version) {
        self.document = version.document;
        let document = self.document.as_ref();
        let exists = |id: &LayerId| document.is_some_and(|it| it.layer(*id).is_some());
        // Undoing a deletion selects the layer that is back.
        let selected = self.selected.filter(exists);
        let selected = selected.or(version.selected.filter(exists));
        if document.is_none() {
            self.tool = Tool::Select;
        }
        self.drag = None;
        self.select(selected);
    }

    fn selected_layer_mut(&mut self) -> Option<&mut Layer> {
        self.document.as_mut()?.layer_mut(self.selected?)
    }

    fn select(&mut self, id: Option<LayerId>) {
        self.selected = id;
        if self.editing != id {
            self.editing = None;
        }
    }

    /// The tools that add layers need a canvas to click on.
    fn pick_tool(&mut self, tool: Tool) {
        if tool.adds_layers() && self.document.is_none() {
            return;
        }
        if tool == Tool::Shape {
            // The toolbar is about the next shape, until there is one.
            self.select(None);
        }
        self.tool = tool;
    }

    /// Adds a text layer centered on `center` and starts typing over its text. Goes back to
    /// the select tool, so that the click that ends the typing adds no other text.
    fn add_text(&mut self, font: FontChoice, center: Pos2) {
        if let Some(document) = &mut self.document {
            let id = document.add_text("Text", font, center);
            self.tool = Tool::Select;
            self.selected = Some(id);
            self.editing = Some(id);
            self.select_all = true;
        }
    }

    /// Adds a shape and selects it. The shape tool stays, to draw more of them.
    fn add_shape(&mut self, rect: Rect) {
        if let Some(document) = &mut self.document {
            let next = self.next_shape;
            let id = document.add_shape(next.style, rect);
            if let Some(layer) = document.layer_mut(id)
                && let LayerKind::Shape(shape) = &mut layer.kind
            {
                shape.outline_width = next.outline_width.unwrap_or(shape.outline_width);
                layer.opacity = next.opacity.unwrap_or(layer.opacity);
            }
            self.select(Some(id));
        }
    }

    fn apply(&mut self, id: LayerId, action: LayerAction) {
        if let Some(document) = &mut self.document {
            let next = document.apply(id, action);
            if document.layers().is_empty() {
                // Start over, so that the next image sets the size of the canvas.
                self.document = None;
                self.tool = Tool::Select;
            }
            self.select(next);
        }
    }

    fn handle_keys(&mut self, ui: &Ui) {
        // An open menu is used with the arrow keys.
        if ui.ctx().egui_wants_keyboard_input() || Popup::is_any_open(ui.ctx()) {
            return;
        }
        let (cut, copy) = ui.input(|input| {
            let has = |event| input.events.contains(&event);
            (has(Event::Cut), has(Event::Copy))
        });
        if cut && !ui.input(|input| input.pointer.any_down()) {
            self.cut(ui.ctx());
        } else if copy {
            self.copy(ui.ctx());
        }
        let (keys, pointer_down) = ui.input(|input| {
            let keys = input.events.iter().filter_map(|event| match event {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => Some((*key, *modifiers)),
                _ => None,
            });
            (keys.collect::<Vec<_>>(), input.pointer.any_down())
        });
        for (key, modifiers) in keys {
            self.handle_key(key, modifiers, pointer_down);
        }
    }

    fn handle_key(&mut self, key: Key, modifiers: Modifiers, pointer_down: bool) {
        let plain = modifiers.is_none();
        let command = modifiers.matches_exact(Modifiers::COMMAND);
        let command_shift = modifiers.matches_exact(Modifiers::COMMAND | Modifiers::SHIFT);
        match key {
            Key::Escape if self.tool.adds_layers() => self.tool = Tool::Select,
            Key::Delete => self.delete(),
            // The pointer may be in the middle of a change, which has to end first.
            Key::Z if command && !pointer_down => self.undo(),
            Key::Z if command_shift && !pointer_down => self.redo(),
            Key::Y if command && !pointer_down => self.redo(),
            Key::V if plain && !pointer_down => self.pick_tool(Tool::Select),
            Key::R if plain && !pointer_down => self.pick_tool(Tool::Resize),
            Key::T if plain && !pointer_down => self.pick_tool(Tool::Text),
            Key::S if plain && !pointer_down => self.pick_tool(Tool::Shape),
            _ => {
                if let Some(offset) = nudge_offset(key, modifiers)
                    && let (Some(id), Some(document)) = (self.selected, &mut self.document)
                {
                    document.nudge(id, offset);
                }
            }
        }
    }
}

/// Whether the user is in the middle of a change: dragging something, typing, or holding an
/// arrow key. All of it becomes one step for undo.
fn is_changing(ui: &Ui) -> bool {
    const ARROWS: [Key; 4] = [
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::ArrowUp,
        Key::ArrowDown,
    ];
    ui.ctx().text_edit_focused()
        || ui.input(|input| {
            input.pointer.any_down() || ARROWS.into_iter().any(|key| input.key_down(key))
        })
}

/// How far an arrow key moves the selected layer, in canvas pixels: 1 for each press or key
/// repeat, or 10 with Shift.
fn nudge_offset(key: Key, modifiers: Modifiers) -> Option<Vec2> {
    let direction = match key {
        Key::ArrowLeft => Vec2::LEFT,
        Key::ArrowRight => Vec2::RIGHT,
        Key::ArrowUp => Vec2::UP,
        Key::ArrowDown => Vec2::DOWN,
        _ => return None,
    };
    if modifiers.is_none() {
        Some(direction)
    } else if modifiers.shift_only() {
        Some(10.0 * direction)
    } else {
        None
    }
}

/// The right-click menu of a layer, on the canvas and in the layers panel.
fn layer_menu(response: &eframe::egui::Response, locked: bool) -> Option<LayerAction> {
    let mut action = None;
    context_menu(response, |ui| {
        let mut item = |ui: &mut Ui, icon, label, danger, value| {
            if menu_item(ui, icon, label, danger).clicked() {
                action = Some(value);
            }
        };
        item(
            ui,
            Icon::PushToFront,
            "Push to front",
            false,
            LayerAction::PushToFront,
        );
        item(
            ui,
            Icon::PushForward,
            "Push forward",
            false,
            LayerAction::PushForward,
        );
        item(
            ui,
            Icon::PushBackward,
            "Push backward",
            false,
            LayerAction::PushBackward,
        );
        item(
            ui,
            Icon::PushToBack,
            "Push to back",
            false,
            LayerAction::PushToBack,
        );
        menu_divider(ui);
        item(
            ui,
            Icon::Duplicate,
            "Duplicate",
            false,
            LayerAction::Duplicate,
        );
        let lock = if locked { "Unlock" } else { "Lock" };
        item(ui, Icon::Lock, lock, false, LayerAction::ToggleLock);
        menu_divider(ui);
        item(ui, Icon::Trash, "Delete", true, LayerAction::Delete);
    });
    action
}
