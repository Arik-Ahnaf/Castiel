//! The tools panel on the left.

use eframe::egui::{Rect, Ui, pos2, vec2};

use super::{Editor, Tool};
use crate::components::{IconButton, Side, docked_panel};
use crate::fonts::FontChoice;
use crate::icons::Icon;

pub fn show(editor: &mut Editor, ui: &mut Ui, area: Rect, caption_font: FontChoice) {
    let panel = Rect::from_min_size(pos2(area.left(), area.center().y - 90.0), vec2(40.0, 180.0));
    docked_panel(ui, panel, Side::Left, "tools-panel");

    let button =
        |row: f32| Rect::from_min_size(panel.min + vec2(6.0, 6.0 + 30.0 * row), vec2(28.0, 28.0));
    let resize = IconButton::new(Icon::Resize, "Resize")
        .size(28.0)
        .icon_size(20.0)
        .bare()
        .selected(editor.tool == Tool::Resize);
    if ui.put(button(0.0), resize).clicked() {
        editor.tool = match editor.tool {
            Tool::Move => Tool::Resize,
            Tool::Resize => Tool::Move,
        };
    }

    let label = if editor.document.is_some() {
        "Add text (T)"
    } else {
        "Add an image first"
    };
    let text = IconButton::new(Icon::Text, label)
        .size(28.0)
        .icon_size(20.0)
        .bare();
    if ui.put(button(1.0), text).clicked() {
        editor.add_text(caption_font);
    }
}
