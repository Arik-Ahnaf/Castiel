//! The layers panel on the right.

use eframe::egui::scroll_area::ScrollBarVisibility;
use eframe::egui::{Align2, FontId, Rect, ScrollArea, Ui, UiBuilder, Vec2, pos2, vec2};

use super::{Editor, LayerKind, layer_menu};
use crate::components::{IconButton, LayerRow, Side, dashed_box, docked_panel, text_size};
use crate::icons::Icon;
use crate::theme::Theme;

const WIDTH: f32 = 130.0;
const MIN_HEIGHT: f32 = 180.0;
const ROW_GAP: f32 = 6.0;

pub fn show(editor: &mut Editor, ui: &mut Ui, area: Rect) {
    let theme = Theme::of(ui.ctx());

    if editor.layers_minimized {
        let panel = Rect::from_min_size(
            pos2(area.right() - 40.0, area.center().y - MIN_HEIGHT / 2.0),
            Vec2::splat(40.0),
        );
        docked_panel(ui, panel, Side::Right, "layers-panel");
        let button = IconButton::new(Icon::Layers, "Show layers")
            .size(32.0)
            .icon_size(18.75)
            .bare();
        if ui.put(panel.shrink(4.0), button).clicked() {
            editor.layers_minimized = false;
        }
        return;
    }

    // Grows with the number of layers, as far as the window allows.
    let count = editor.document.as_ref().map_or(0, |d| d.layers().len());
    let content = 30.0 + count as f32 * (LayerRow::SIZE.y + ROW_GAP) + 6.0;
    let height = content.clamp(MIN_HEIGHT, (area.height() - 240.0).max(MIN_HEIGHT));
    let panel = Rect::from_min_size(
        pos2(area.right() - WIDTH, area.center().y - height / 2.0),
        vec2(WIDTH, height),
    );
    docked_panel(ui, panel, Side::Right, "layers-panel");

    ui.painter().text(
        panel.min + vec2(8.0, 17.0),
        Align2::LEFT_CENTER,
        "Layers",
        FontId::proportional(text_size::MEDIUM),
        theme.ink,
    );
    let minimize = Rect::from_center_size(panel.min + vec2(116.0, 17.0), Vec2::splat(20.0));
    let button = IconButton::new(Icon::Layers, "Hide layers")
        .size(20.0)
        .icon_size(13.4)
        .bare();
    if ui.put(minimize, button).clicked() {
        editor.layers_minimized = true;
    }

    let list = Rect::from_min_max(panel.min + vec2(8.0, 30.0), panel.max - vec2(8.0, ROW_GAP));
    if count == 0 {
        let empty = Rect::from_min_size(panel.min + vec2(8.0, 32.0), vec2(114.0, 140.0));
        dashed_box(ui, empty, theme.ink);
        ui.painter().text(
            empty.center(),
            Align2::CENTER_CENTER,
            "No layers",
            FontId::proportional(text_size::MEDIUM),
            theme.ink,
        );
        return;
    }
    ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
        ScrollArea::vertical()
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = ROW_GAP;
                rows(editor, ui);
            });
    });
}

fn rows(editor: &mut Editor, ui: &mut Ui) {
    let selected = editor.selected;
    let Some(document) = &mut editor.document else {
        return;
    };
    let mut select = None;
    let mut toggled = None;
    let mut action = None;

    for layer in document.layers().iter().rev() {
        let icon = match layer.kind {
            LayerKind::Text(_) => Icon::Text,
            LayerKind::Image(_) => Icon::Image,
            LayerKind::Shape(_) => Icon::Shapes,
        };
        let response = ui
            .push_id(layer.id, |ui| {
                LayerRow {
                    icon,
                    name: &layer.name,
                    selected: selected == Some(layer.id),
                    visible: layer.visible,
                    locked: layer.locked,
                }
                .show(ui)
            })
            .inner;
        if response.visibility_clicked {
            toggled = Some(layer.id);
        } else if response.row.clicked() || response.row.secondary_clicked() {
            select = Some(layer.id);
        }
        if let Some(chosen) = layer_menu(&response.row, layer.locked) {
            action = Some((layer.id, chosen));
        }
    }

    if let Some(layer) = toggled.and_then(|id| document.layer_mut(id)) {
        layer.visible = !layer.visible;
    }
    if select.is_some() {
        editor.select(select);
    }
    if let Some((id, action)) = action {
        editor.apply(id, action);
    }
}
