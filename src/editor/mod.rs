//! The editor page.

mod canvas;
mod document;
mod layers;
mod picture;
mod raster;
mod render;
mod toolbar;
mod tools;

use std::sync::Arc;

use eframe::egui::{
    Align2, CursorIcon, Event, FontId, Id, InputState, Key, Pos2, Rect, Role, Sense, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};

use crate::components::{Button, context_menu, menu_divider, menu_item, text_size};
use crate::fonts::FontChoice;
use crate::icons::Icon;
use crate::theme::Theme;

pub use document::{CanvasAlign, Document, Layer, LayerAction, LayerId, LayerKind, TextAlign};
pub use picture::{Picture, PictureError, check_size};
pub use render::Snapshot;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    /// Click to select a layer, drag to move it, drag its handles to resize it.
    #[default]
    Select,
    /// Drag anywhere on a layer to resize it.
    Resize,
    /// Click on the canvas to add text there.
    Text,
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
    /// The text layer being typed in.
    editing: Option<LayerId>,
    drag: Option<canvas::Drag>,
}

impl Editor {
    pub fn demo() -> Self {
        let document = Document::demo();
        Self {
            selected: document.layers().last().map(|layer| layer.id),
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
        action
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

    /// The text tool needs a canvas to click on.
    fn pick_text_tool(&mut self) {
        if self.document.is_some() {
            self.tool = Tool::Text;
        }
    }

    /// Adds a text layer centered on `center` and starts typing in it. Goes back to
    /// the select tool, so that the click that ends the typing adds no other text.
    fn add_text(&mut self, font: FontChoice, center: Pos2) {
        if let Some(document) = &mut self.document {
            let id = document.add_text("Your text", font, center);
            self.tool = Tool::Select;
            self.selected = Some(id);
            self.editing = Some(id);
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
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let (text, cancel, delete, nudge) = ui.input(|input| {
            (
                input.key_pressed(Key::T) && input.modifiers.is_none(),
                input.key_pressed(Key::Escape),
                input.key_pressed(Key::Delete),
                nudge_offset(input),
            )
        });
        if text {
            self.pick_text_tool();
        }
        if cancel && self.tool == Tool::Text {
            self.tool = Tool::Select;
        }
        if let Some(id) = self.selected.filter(|_| delete) {
            self.apply(id, LayerAction::Delete);
        }
        if let (Some(id), Some(document)) = (self.selected, &mut self.document)
            && nudge != Vec2::ZERO
        {
            document.nudge(id, nudge);
        }
    }
}

/// How far the arrow keys pressed in this frame move the selected layer, in canvas
/// pixels: 1 for each press or key repeat, or 10 with Shift.
fn nudge_offset(input: &InputState) -> Vec2 {
    let mut offset = Vec2::ZERO;
    for event in &input.events {
        let Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = event
        else {
            continue;
        };
        let direction = match key {
            Key::ArrowLeft => Vec2::LEFT,
            Key::ArrowRight => Vec2::RIGHT,
            Key::ArrowUp => Vec2::UP,
            Key::ArrowDown => Vec2::DOWN,
            _ => continue,
        };
        if modifiers.is_none() {
            offset += direction;
        } else if modifiers.shift_only() {
            offset += 10.0 * direction;
        }
    }
    offset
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
