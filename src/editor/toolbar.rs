//! The toolbar at the top, which changes with the selected layer.

use eframe::egui::{Align, Layout, Rect, Ui, UiBuilder, pos2, vec2};

use super::document::{ImageLayer, TextLayer};
use super::{CanvasAlign, Editor, LayerKind};
use crate::components::{
    Dropdown, Glyph, IconButton, Side, ValueField, color_button, docked_panel,
};
use crate::fonts::FontChoice;
use crate::icons::Icon;

const GROUP_GAP: f32 = 8.0;
const BUTTON_GAP: f32 = 4.0;

pub fn show(editor: &mut Editor, ui: &mut Ui, area: Rect) {
    let Some(layer) = editor.selected_layer_mut() else {
        return;
    };
    let id = layer.id;
    let mut align = None;

    let width = match layer.kind {
        LayerKind::Text(_) => 420.0,
        LayerKind::Image(_) => 416.0,
    };
    let bar = Rect::from_min_size(
        pos2((area.center().x - width / 2.0).round(), area.top()),
        vec2(width, 40.0),
    );
    docked_panel(ui, bar, Side::Top, "properties-toolbar");

    let builder = UiBuilder::new()
        .id_salt(("toolbar", id))
        .max_rect(bar.shrink(8.0))
        .layout(Layout::left_to_right(Align::Center));
    ui.scope_builder(builder, |ui| {
        ui.spacing_mut().item_spacing.x = GROUP_GAP;
        ui.spacing_mut().interact_size.y = 24.0;
        match &mut layer.kind {
            LayerKind::Text(text) => text_controls(ui, text),
            LayerKind::Image(image) => align = image_controls(ui, image, &mut layer.rotation),
        }
        ui.add(
            ValueField::new(
                Glyph::Icon(Icon::Opacity, 14.0),
                &mut layer.opacity,
                0.0..=100.0,
                "Opacity",
            )
            .width(52.0),
        );
    });

    if let (Some(align), Some(document)) = (align, &mut editor.document) {
        document.align(id, align);
    }
}

fn text_controls(ui: &mut Ui, text: &mut TextLayer) {
    Dropdown::new("Font", &FontChoice::ALL)
        .compact()
        .show(ui, &mut text.font);
    let size_before = text.size;
    ui.add(ValueField::new(
        Glyph::Letter("S"),
        &mut text.size,
        4.0..=999.0,
        "Font size",
    ));
    text.outline_width *= text.size / size_before;

    group(ui, |ui| {
        let bold = IconButton::new(Icon::Bold, "Bold").selected(text.bold);
        if ui.add(bold).clicked() {
            text.bold = !text.bold;
        }
        let italic = IconButton::new(Icon::Italic, "Italic").selected(text.italic);
        if ui.add(italic).clicked() {
            text.italic = !text.italic;
        }
    });
    group(ui, |ui| {
        for (align, icon, label) in [
            (Align::Min, Icon::TextAlignLeft, "Align text left"),
            (Align::Center, Icon::TextAlignCenter, "Center text"),
            (Align::Max, Icon::TextAlignRight, "Align text right"),
        ] {
            let button = IconButton::new(icon, label).selected(text.align == align);
            if ui.add(button).clicked() {
                text.align = align;
            }
        }
    });
    group(ui, |ui| {
        color_button(ui, Icon::Fill, &mut text.fill, "Text color");
        color_button(ui, Icon::Pen, &mut text.outline, "Outline color");
    });
}

fn image_controls(ui: &mut Ui, image: &mut ImageLayer, rotation: &mut f32) -> Option<CanvasAlign> {
    ui.add(ValueField::new(
        Glyph::Letter("R"),
        rotation,
        -360.0..=360.0,
        "Rotation",
    ));
    group(ui, |ui| {
        let flip = IconButton::with_glyph(Glyph::Letter("H"), "Flip horizontally")
            .selected(image.flip_horizontal);
        if ui.add(flip).clicked() {
            image.flip_horizontal = !image.flip_horizontal;
        }
        let flip = IconButton::with_glyph(Glyph::Letter("V"), "Flip vertically")
            .selected(image.flip_vertical);
        if ui.add(flip).clicked() {
            image.flip_vertical = !image.flip_vertical;
        }
    });
    group(ui, |ui| {
        ui.add(IconButton::new(Icon::Crop, "Cropping is not available yet"));
        ui.add(IconButton::with_glyph(
            Glyph::Letter("P"),
            "Replacing the image is not available yet",
        ));
    });

    let mut chosen = None;
    group(ui, |ui| {
        for (align, icon, label) in [
            (CanvasAlign::Left, Icon::LayerAlignLeft, "Align left"),
            (CanvasAlign::Center, Icon::LayerAlignCenter, "Align center"),
            (CanvasAlign::Right, Icon::LayerAlignRight, "Align right"),
            (CanvasAlign::Top, Icon::LayerAlignTop, "Align top"),
            (CanvasAlign::Middle, Icon::LayerAlignMiddle, "Align middle"),
            (CanvasAlign::Bottom, Icon::LayerAlignBottom, "Align bottom"),
        ] {
            if ui
                .add(IconButton::new(icon, label).icon_size(13.2))
                .clicked()
            {
                chosen = Some(align);
            }
        }
    });
    chosen
}

/// Buttons that belong together, closer to each other than to the rest.
fn group(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = BUTTON_GAP;
        content(ui);
    });
}
