//! The toolbar at the top, which changes with the selected layer.

use eframe::egui::{Align, Layout, Rect, Ui, UiBuilder, pos2, vec2};

use super::document::{ImageLayer, TextAlign, TextLayer};
use super::{CanvasAlign, Editor, LayerKind};
use crate::components::{
    Dropdown, Glyph, IconButton, Side, ValueField, color_button, docked_panel, split_button,
};
use crate::fonts::FontChoice;
use crate::icons::Icon;
use crate::theme::Theme;

const BUTTON_GAP: f32 = 4.0;

const LAYER_ALIGNMENTS: [(CanvasAlign, Icon, &str); 6] = [
    (CanvasAlign::Left, Icon::LayerAlignLeft, "Align left"),
    (CanvasAlign::Center, Icon::LayerAlignCenter, "Align center"),
    (CanvasAlign::Right, Icon::LayerAlignRight, "Align right"),
    (CanvasAlign::Top, Icon::LayerAlignTop, "Align top"),
    (CanvasAlign::Middle, Icon::LayerAlignMiddle, "Align middle"),
    (CanvasAlign::Bottom, Icon::LayerAlignBottom, "Align bottom"),
];

pub fn show(editor: &mut Editor, ui: &mut Ui, area: Rect) {
    let Some(layer) = editor.selected_layer_mut() else {
        return;
    };
    let id = layer.id;
    let mut align = None;

    let (width, group_gap) = match layer.kind {
        LayerKind::Text(_) => (420.0, 6.0),
        LayerKind::Image(_) => (416.0, 8.0),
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
        ui.spacing_mut().item_spacing.x = group_gap;
        ui.spacing_mut().interact_size.y = 24.0;
        match &mut layer.kind {
            LayerKind::Text(text) => align = text_controls(ui, text),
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

fn text_controls(ui: &mut Ui, text: &mut TextLayer) -> Option<CanvasAlign> {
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
    text_align_controls(ui, &mut text.align);
    group(ui, |ui| {
        color_button(ui, Icon::Fill, &mut text.fill, "Text color");
        color_button(ui, Icon::Pen, &mut text.outline, "Outline color");
    });
    layer_align_menu(ui)
}

/// A button that justifies the text, and a menu with the other alignments.
fn text_align_controls(ui: &mut Ui, align: &mut TextAlign) {
    let theme = Theme::of(ui.ctx());
    let mut chosen = None;
    let justify = IconButton::new(Icon::TextAlignJustify, "Justify text")
        .selected(*align == TextAlign::Justify);
    let justify = split_button(ui, justify, "More text alignments", |ui| {
        for (option, icon, label) in [
            (TextAlign::Left, Icon::TextAlignLeft, "Align text left"),
            (TextAlign::Center, Icon::TextAlignCenter, "Center text"),
            (TextAlign::Right, Icon::TextAlignRight, "Align text right"),
        ] {
            let button = IconButton::new(icon, label)
                .fill(theme.panel)
                .selected(*align == option);
            if ui.add(button).clicked() {
                chosen = Some(option);
            }
        }
    });
    if justify.clicked() {
        chosen = Some(TextAlign::Justify);
    }
    *align = chosen.unwrap_or(*align);
}

/// A button that aligns the layer with the canvas's left edge, and a menu with the rest.
fn layer_align_menu(ui: &mut Ui) -> Option<CanvasAlign> {
    let theme = Theme::of(ui.ctx());
    let [first, rest @ ..] = LAYER_ALIGNMENTS;
    let button = |(_, icon, label)| IconButton::new(icon, label).icon_size(13.2);
    let mut chosen = None;
    let main = split_button(ui, button(first), "More alignments", |ui| {
        for option in rest {
            if ui.add(button(option).fill(theme.panel)).clicked() {
                chosen = Some(option.0);
            }
        }
    });
    if main.clicked() {
        chosen = Some(first.0);
    }
    chosen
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
        for (align, icon, label) in LAYER_ALIGNMENTS {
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
