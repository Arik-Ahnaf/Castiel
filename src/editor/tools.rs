//! The tools panel on the left.

use eframe::egui::{Rect, Ui, pos2, vec2};

use super::{Editor, Tool};
use crate::components::{IconButton, Side, docked_panel};
use crate::icons::Icon;

pub fn show(editor: &mut Editor, ui: &mut Ui, area: Rect) {
    let panel = Rect::from_min_size(pos2(area.left(), area.center().y - 90.0), vec2(40.0, 180.0));
    docked_panel(ui, panel, Side::Left, "tools-panel");

    let mut tool_button = |row: f32, icon, label, selected| {
        let rect = Rect::from_min_size(panel.min + vec2(6.0, 6.0 + 30.0 * row), vec2(28.0, 28.0));
        let button = IconButton::new(icon, label)
            .size(28.0)
            .icon_size(20.0)
            .bare()
            .selected(selected);
        ui.put(rect, button).clicked()
    };

    let tool = editor.tool;
    if tool_button(
        0.0,
        Icon::ArrowPointer,
        "Select and move",
        tool == Tool::Select,
    ) {
        editor.tool = Tool::Select;
    }
    if tool_button(1.0, Icon::Resize, "Resize", tool == Tool::Resize) {
        editor.tool = Tool::Resize;
    }
    let label = if editor.document.is_some() {
        "Add text (T)"
    } else {
        "Add an image first"
    };
    if tool_button(2.0, Icon::Text, label, tool == Tool::Text) {
        editor.pick_text_tool();
    }
}
