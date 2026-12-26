//! The tools panel on the left.

use eframe::egui::{Rect, Ui, pos2, vec2};

use super::{Editor, Tool};
use crate::components::{IconButton, Side, docked_panel};
use crate::icons::Icon;

const WIDTH: f32 = 40.0;
const BUTTON: f32 = 28.0;
const ICON: f32 = 20.0;
/// The gap between two buttons.
const GAP: f32 = 2.0;
/// The space between the panel's edges and the icons, which are smaller than their buttons.
const MARGIN: f32 = 10.0;

pub fn show(editor: &mut Editor, ui: &mut Ui, area: Rect) {
    let (text_label, shape_label) = if editor.document.is_some() {
        ("Add text (T)", "Add shapes (S)")
    } else {
        ("Add an image first", "Add an image first")
    };
    let tools = [
        (Tool::Select, Icon::ArrowPointer, "Select and move (V)"),
        (Tool::Resize, Icon::Resize, "Resize (R)"),
        (Tool::Text, Icon::Text, text_label),
        (Tool::Shape, Icon::Shapes, shape_label),
    ];

    // The panel is as high as its tools need.
    let step = BUTTON + GAP;
    let height = 2.0 * MARGIN + ICON + step * (tools.len() - 1) as f32;
    let panel = Rect::from_min_size(
        pos2(area.left(), area.center().y - height / 2.0),
        vec2(WIDTH, height),
    );
    docked_panel(ui, panel, Side::Left, "tools-panel");

    let inset = MARGIN - (BUTTON - ICON) / 2.0;
    let mut button = Rect::from_min_size(panel.min + vec2(inset, inset), vec2(BUTTON, BUTTON));
    for (tool, icon, label) in tools {
        let icon_button = IconButton::new(icon, label)
            .size(BUTTON)
            .icon_size(ICON)
            .bare()
            .selected(editor.tool == tool);
        if ui.put(button, icon_button).clicked() {
            editor.pick_tool(tool);
        }
        button = button.translate(vec2(0.0, step));
    }
}
