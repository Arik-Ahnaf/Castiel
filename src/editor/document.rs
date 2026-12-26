//! The meme being edited: a canvas and its layers. Nothing here draws anything.

use std::sync::Arc;

use eframe::egui::{Color32, Pos2, Rect, Vec2, pos2, vec2};

use super::shape::{ShapeKind, ShapeLayer};
use super::{Picture, ShapeStyle};
use crate::fonts::FontChoice;

pub type LayerId = u64;

/// The shortest side of an image or shape, so that it can still be grabbed.
const MIN_SIDE: f32 = 8.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub size: Vec2,
    /// From back to front.
    layers: Vec<Layer>,
    next_id: LayerId,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub id: LayerId,
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    /// From 0 to 100.
    pub opacity: f32,
    /// Position in canvas pixels, before rotation.
    pub rect: Rect,
    /// Clockwise around the center, in degrees.
    pub rotation: f32,
    pub kind: LayerKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LayerKind {
    Text(TextLayer),
    Image(ImageLayer),
    Shape(ShapeLayer),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextLayer {
    pub text: String,
    pub font: FontChoice,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub align: TextAlign,
    pub fill: Color32,
    pub outline: Color32,
    pub outline_width: f32,
    /// The box is as wide as its text, up to this width, where the text wraps. `None` once
    /// the user has set the width.
    pub fit_width: Option<f32>,
    /// The height set by the user. The box is higher if its text needs that.
    pub min_height: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImageLayer {
    pub source: ImageSource,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ImageSource {
    /// A drawing that comes with the app.
    Bundled {
        uri: &'static str,
        bytes: &'static [u8],
    },
    Picture(Arc<Picture>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerAction {
    PushToFront,
    PushForward,
    PushBackward,
    PushToBack,
    Duplicate,
    ToggleLock,
    Delete,
}

/// How the lines of a text layer sit in its box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    #[default]
    Center,
    Right,
    /// Stretches every line but the last to the full width.
    Justify,
}

/// Where to line a layer up with the canvas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CanvasAlign {
    Left,
    #[default]
    Center,
    Right,
    Top,
    Middle,
    Bottom,
}

impl TextLayer {
    /// The height of a box around one line of text, with the spacing from the design.
    pub fn line_box_height(size: f32) -> f32 {
        size * 38.0 / 24.0
    }

    /// The narrowest box, so that it can still be grabbed when it is empty.
    fn min_width(&self) -> f32 {
        self.size
    }
}

impl Layer {
    pub fn radians(&self) -> f32 {
        self.rotation.to_radians()
    }

    /// Turns `point` around the layer's center into the layer's unrotated space.
    pub fn to_local(&self, point: Pos2) -> Pos2 {
        rotate(point, self.rect.center(), -self.radians())
    }

    pub fn contains(&self, point: Pos2) -> bool {
        self.rect.contains(self.to_local(point))
    }

    /// Like [`Self::contains`], but leaves out the empty corners around a shape.
    pub fn hit(&self, point: Pos2) -> bool {
        match &self.kind {
            LayerKind::Shape(shape) => shape.style.kind.contains(self.rect, self.to_local(point)),
            LayerKind::Text(_) | LayerKind::Image(_) => self.contains(point),
        }
    }

    /// The corners as they appear on the canvas, clockwise from the top left.
    pub fn corners(&self) -> [Pos2; 4] {
        [
            self.rect.left_top(),
            self.rect.right_top(),
            self.rect.right_bottom(),
            self.rect.left_bottom(),
        ]
        .map(|corner| rotate(corner, self.rect.center(), self.radians()))
    }

    /// Changes the size. The point at `anchor`, a fraction of the size from the top left
    /// corner, stays where it appears on the canvas.
    pub fn set_size(&mut self, size: Vec2, anchor: Vec2) {
        // Ignore rounding errors, which would make the layer drift.
        if (self.rect.size() - size).abs().max_elem() < 0.01 {
            return;
        }
        let position = |layer: &Self| {
            let point = layer.rect.min + layer.rect.size() * anchor;
            rotate(point, layer.rect.center(), layer.radians())
        };
        let before = position(self);
        self.rect = Rect::from_min_size(self.rect.min, size);
        self.rect = self.rect.translate(before - position(self));
    }

    /// Makes a text box as large as it has to be. `needed` is the size of its text when it
    /// wraps at a width.
    fn fit_text(&mut self, needed: impl Fn(&TextLayer, f32) -> Vec2) {
        let LayerKind::Text(text) = &self.kind else {
            return;
        };
        let needed = needed(text, text.fit_width.unwrap_or(self.rect.width()));
        let width = match text.fit_width {
            Some(largest) => needed.x.min(largest).max(text.min_width()),
            None => self.rect.width(),
        };
        // It grows away from the side that the lines start from.
        let x = match text.align {
            TextAlign::Left | TextAlign::Justify => 0.0,
            TextAlign::Center => 0.5,
            TextAlign::Right => 1.0,
        };
        let height = needed.y.max(text.min_height);
        self.set_size(vec2(width, height), vec2(x, 0.0));
    }

    /// Moves sides of a shape or text box by `offset` on the canvas, and keeps the size of the
    /// letters.
    /// `sides` has -1 for the left or top side, 1 for the right or bottom one, and 0 for none.
    /// A text box never gets smaller than its text, see [`Self::fit_text`] for `needed`.
    pub fn stretch(&mut self, sides: Vec2, offset: Vec2, needed: impl Fn(&TextLayer, f32) -> Vec2) {
        let offset = eframe::emath::Rot2::from_angle(-self.radians()) * offset;
        let mut size = self.rect.size() + sides * offset;
        match &mut self.kind {
            LayerKind::Text(text) => {
                if sides.x != 0.0 {
                    size.x = size.x.max(text.min_width());
                    text.fit_width = None;
                }
                if sides.y != 0.0 {
                    text.min_height = size.y.max(0.0);
                }
                size.y = needed(text, text.fit_width.unwrap_or(size.x))
                    .y
                    .max(text.min_height);
            }
            LayerKind::Shape(_) => size = size.max(Vec2::splat(MIN_SIDE)),
            LayerKind::Image(_) => return,
        }
        let anchor = |side: f32| if side < 0.0 { 1.0 } else { 0.0 };
        self.set_size(size, vec2(anchor(sides.x), anchor(sides.y)));
    }

    /// Scales an image or shape so that `corner` follows `pointer`. The opposite corner stays where
    /// it is.
    pub fn resize(&mut self, corner: usize, pointer: Pos2) {
        let anchor = self.corners()[(corner + 2) % 4];
        let to_corner = self.corners()[corner] - anchor;
        // Project the pointer on the diagonal, which keeps the proportions.
        let scale = (pointer - anchor).dot(to_corner) / to_corner.length_sq();
        let scale = scale.max(MIN_SIDE / self.rect.size().min_elem());

        self.rect =
            Rect::from_center_size(anchor + to_corner * scale / 2.0, self.rect.size() * scale);
    }
}

/// The box of a shape that is drawn from `start` to `end`, with equal sides if it is `even`.
pub fn drawn_rect(start: Pos2, end: Pos2, even: bool) -> Rect {
    let offset = end - start;
    let mut size = offset.abs().max(Vec2::splat(MIN_SIDE));
    if even {
        size = Vec2::splat(size.max_elem());
    }
    let direction = |offset: f32| if offset < 0.0 { -1.0 } else { 1.0 };
    let size = size * vec2(direction(offset.x), direction(offset.y));
    Rect::from_two_pos(start, start + size)
}

pub fn rotate(point: Pos2, center: Pos2, radians: f32) -> Pos2 {
    center + eframe::emath::Rot2::from_angle(radians) * (point - center)
}

impl Document {
    pub fn new(size: Vec2) -> Self {
        Self {
            size,
            layers: Vec::new(),
            next_id: 1,
        }
    }

    /// The meme drawn in the design.
    pub fn demo() -> Self {
        let mut document = Self::new(vec2(270.0, 300.0));
        document.add(
            "Image",
            Rect::from_min_size(Pos2::ZERO, document.size),
            LayerKind::Image(ImageLayer {
                source: ImageSource::Bundled {
                    uri: "bytes://demo/cat.svg",
                    bytes: include_bytes!("../../assets/demo/cat.svg"),
                },
                flip_horizontal: false,
                flip_vertical: false,
            }),
        );
        for (text, top) in [("When it works", 12.0), ("On the first try", 248.0)] {
            let id = document.add_text(text, FontChoice::Lovelo, Pos2::ZERO);
            if let Some(layer) = document.layer_mut(id) {
                layer.rect = Rect::from_min_size(pos2(16.0, top), vec2(238.0, 38.0));
            }
        }
        document
    }

    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.iter().find(|layer| layer.id == id)
    }

    pub fn layer_mut(&mut self, id: LayerId) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|layer| layer.id == id)
    }

    /// The front visible layer at a point on the canvas.
    pub fn layer_at(&self, point: Pos2) -> Option<LayerId> {
        self.layers
            .iter()
            .rev()
            .find(|layer| layer.visible && layer.hit(point))
            .map(|layer| layer.id)
    }

    pub fn add(&mut self, name: impl Into<String>, rect: Rect, kind: LayerKind) -> LayerId {
        let id = self.next_id;
        self.next_id += 1;
        self.layers.push(Layer {
            id,
            name: name.into(),
            visible: true,
            locked: false,
            opacity: 100.0,
            rect,
            rotation: 0.0,
            kind,
        });
        id
    }

    /// `base`, with a number if there already is a layer with that name.
    fn free_name(&self, base: &str) -> String {
        let numbers = self.layers.iter().filter_map(|layer| {
            let rest = layer.name.strip_prefix(base)?;
            if rest.is_empty() {
                Some(1)
            } else {
                rest.strip_prefix(' ')?.parse::<u32>().ok()
            }
        });
        match numbers.max() {
            Some(number) => format!("{base} {}", number.saturating_add(1)),
            None => base.to_owned(),
        }
    }

    /// Adds a shape. Its outline fits the size of the canvas.
    pub fn add_shape(&mut self, style: ShapeStyle, rect: Rect) -> LayerId {
        self.add(
            self.free_name(style.kind.name()),
            rect,
            LayerKind::Shape(ShapeLayer {
                style,
                outline_width: self.shape_outline_width(),
            }),
        )
    }

    /// The width of a new shape's outline, in whole pixels like in the toolbar.
    pub fn shape_outline_width(&self) -> f32 {
        (self.size.min_elem() * 3.0 / 270.0).round().max(1.0)
    }

    /// The box of a shape that is added with a single click on `center`.
    pub fn new_shape_rect(&self, center: Pos2) -> Rect {
        let side = (self.size.min_elem() * 44.0 / 270.0).max(MIN_SIDE);
        Rect::from_center_size(center, Vec2::splat(side))
    }

    /// Turns a shape into another one, in the same box.
    pub fn set_shape_kind(&mut self, id: LayerId, kind: ShapeKind) {
        let name = self.free_name(kind.name());
        if let Some(layer) = self.layer_mut(id)
            && let LayerKind::Shape(shape) = &mut layer.kind
            && shape.style.kind != kind
        {
            shape.style.kind = kind;
            layer.name = name;
        }
    }

    /// Adds an image in the center, made smaller if it is larger than the canvas.
    pub fn add_image(&mut self, picture: Arc<Picture>) -> LayerId {
        let size = picture.size();
        let scale = (self.size / size).min_elem().min(1.0);
        let rect = Rect::from_center_size((self.size / 2.0).to_pos2(), size * scale);
        self.add(
            self.free_name("Image"),
            rect,
            LayerKind::Image(ImageLayer {
                source: ImageSource::Picture(picture),
                flip_horizontal: false,
                flip_vertical: false,
            }),
        )
    }

    /// Adds a caption centered on a point on the canvas. Its box fits the text after
    /// [`Self::fit_text_boxes`].
    pub fn add_text(&mut self, text: &str, font: FontChoice, center: Pos2) -> LayerId {
        let size = (self.size.x * 24.0 / 270.0).max(8.0);
        let largest_width = self.size.x * 0.88;
        let box_size = vec2(largest_width, TextLayer::line_box_height(size));
        let rect = Rect::from_center_size(center, box_size);
        let number = 1 + self
            .layers
            .iter()
            .filter_map(|layer| layer.name.strip_prefix("Text ")?.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        self.add(
            format!("Text {number}"),
            rect,
            LayerKind::Text(TextLayer {
                text: text.to_owned(),
                font,
                size,
                bold: false,
                italic: false,
                align: TextAlign::Center,
                fill: Color32::WHITE,
                outline: Color32::from_rgb(0x3F, 0x38, 0x57),
                outline_width: size / 8.0,
                fit_width: Some(largest_width),
                min_height: 0.0,
            }),
        )
    }

    /// Adds a copy of a layer in front, which may come from another document.
    pub fn paste(&mut self, layer: &Layer) -> LayerId {
        let mut copy = layer.clone();
        copy.id = self.next_id;
        self.next_id += 1;
        copy.visible = true;
        copy.locked = false;
        if self.layers.iter().any(|layer| layer.name == copy.name) {
            copy.name = format!("{} copy", copy.name);
        }
        let canvas = Rect::from_min_size(Pos2::ZERO, self.size);
        if !canvas.contains(copy.rect.center()) {
            copy.rect.set_center(canvas.center());
        }
        // Don't cover the original, or what was pasted before.
        while self.layers.iter().any(|layer| layer.rect == copy.rect) {
            copy.rect = copy.rect.translate(Vec2::splat(10.0));
        }
        let id = copy.id;
        self.layers.push(copy);
        id
    }

    /// Changes the size of the canvas and keeps the layers as they are. They stay at the same
    /// place from the center, so the canvas is cut off or extended equally on opposite sides.
    pub fn set_size(&mut self, size: Vec2) {
        // Whole pixels, so that images stay sharp.
        let offset = ((size - self.size) / 2.0).round();
        self.size = size;
        for layer in &mut self.layers {
            layer.rect = layer.rect.translate(offset);
        }
    }

    /// Makes every text box as large as it has to be. `needed` is the size of a text when it
    /// wraps at a width.
    pub fn fit_text_boxes(&mut self, needed: impl Fn(&TextLayer, f32) -> Vec2) {
        for layer in &mut self.layers {
            layer.fit_text(&needed);
        }
    }

    /// Lines the layer's visible bounds up with an edge or the center of the canvas.
    pub fn align(&mut self, id: LayerId, align: CanvasAlign) {
        let size = self.size;
        let Some(layer) = self.layer_mut(id).filter(|layer| !layer.locked) else {
            return;
        };
        let bounds = Rect::from_points(&layer.corners());
        let offset = match align {
            CanvasAlign::Left => vec2(-bounds.left(), 0.0),
            CanvasAlign::Center => vec2(size.x / 2.0 - bounds.center().x, 0.0),
            CanvasAlign::Right => vec2(size.x - bounds.right(), 0.0),
            CanvasAlign::Top => vec2(0.0, -bounds.top()),
            CanvasAlign::Middle => vec2(0.0, size.y / 2.0 - bounds.center().y),
            CanvasAlign::Bottom => vec2(0.0, size.y - bounds.bottom()),
        };
        layer.rect = layer.rect.translate(offset);
    }

    /// Moves a layer by `offset` canvas pixels, unless it is locked or hidden.
    pub fn nudge(&mut self, id: LayerId, offset: Vec2) {
        if let Some(layer) = self.layer_mut(id)
            && layer.visible
            && !layer.locked
        {
            layer.rect = layer.rect.translate(offset);
        }
    }

    /// Runs a menu action. Returns the layer that should be selected afterwards.
    pub fn apply(&mut self, id: LayerId, action: LayerAction) -> Option<LayerId> {
        let index = self.layers.iter().position(|layer| layer.id == id)?;
        let last = self.layers.len() - 1;
        let move_to = |layers: &mut Vec<Layer>, target: usize| {
            let layer = layers.remove(index);
            layers.insert(target, layer);
        };
        match action {
            LayerAction::PushToFront => move_to(&mut self.layers, last),
            LayerAction::PushForward => move_to(&mut self.layers, (index + 1).min(last)),
            LayerAction::PushBackward => move_to(&mut self.layers, index.saturating_sub(1)),
            LayerAction::PushToBack => move_to(&mut self.layers, 0),
            LayerAction::ToggleLock => self.layers[index].locked ^= true,
            LayerAction::Duplicate => {
                let mut copy = self.layers[index].clone();
                copy.id = self.next_id;
                copy.name = format!("{} copy", copy.name);
                copy.locked = false;
                copy.rect = copy.rect.translate(Vec2::splat(10.0));
                self.next_id += 1;
                let copy_id = copy.id;
                self.layers.insert(index + 1, copy);
                return Some(copy_id);
            }
            LayerAction::Delete => {
                self.layers.remove(index);
                return None;
            }
        }
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(document: &Document) -> Vec<&str> {
        document.layers().iter().map(|l| l.name.as_str()).collect()
    }

    #[test]
    fn layers_can_be_reordered() {
        let mut document = Document::demo();
        let image = document.layers()[0].id;
        document.apply(image, LayerAction::PushForward);
        assert_eq!(names(&document), ["Text 1", "Image", "Text 2"]);
        document.apply(image, LayerAction::PushToFront);
        document.apply(image, LayerAction::PushForward);
        assert_eq!(names(&document), ["Text 1", "Text 2", "Image"]);
        document.apply(image, LayerAction::PushToBack);
        document.apply(image, LayerAction::PushBackward);
        assert_eq!(names(&document), ["Image", "Text 1", "Text 2"]);
    }

    #[test]
    fn duplicate_goes_in_front_and_gets_selected() {
        let mut document = Document::demo();
        let image = document.layers()[0].id;
        let copy = document.apply(image, LayerAction::Duplicate);
        assert_eq!(names(&document)[..2], ["Image", "Image copy"]);
        assert_eq!(copy, Some(document.layers()[1].id));
        assert_eq!(document.apply(image, LayerAction::Delete), None);
        assert_eq!(names(&document)[0], "Image copy");
    }

    #[test]
    fn pasted_layers_never_cover_each_other() {
        let mut document = Document::demo();
        let text = document.layers()[2].clone();
        let (first, second) = (document.paste(&text), document.paste(&text));
        let rect = |id| document.layer(id).unwrap().rect;
        assert_eq!(rect(first), text.rect.translate(Vec2::splat(10.0)));
        assert_eq!(rect(second), text.rect.translate(Vec2::splat(20.0)));

        // On a canvas without it, it keeps its place, or moves to the center if that is outside.
        let mut large = Document::new(Vec2::splat(500.0));
        let id = large.paste(&text);
        assert_eq!(large.layer(id).unwrap(), &Layer { id, ..text.clone() });
        let mut small = Document::new(Vec2::splat(100.0));
        let id = small.paste(&text);
        let rect = small.layer(id).unwrap().rect;
        assert_eq!(rect.center(), pos2(50.0, 50.0));
    }

    #[test]
    fn a_new_canvas_size_keeps_the_layers_around_the_center() {
        let mut document = Document::demo();
        let before = document.clone();
        document.set_size(vec2(371.0, 200.0));
        assert_eq!(document.size, vec2(371.0, 200.0));
        for (layer, old) in document.layers().iter().zip(before.layers()) {
            // Half a pixel to the right is rounded away.
            assert_eq!(layer.rect, old.rect.translate(vec2(51.0, -50.0)));
        }
        document.set_size(before.size);
        assert_eq!(document, before);
    }

    #[test]
    fn hidden_layers_cannot_be_hit() {
        let mut document = Document::demo();
        let point = pos2(135.0, 267.0);
        let text = document.layer_at(point).unwrap();
        assert_eq!(document.layer(text).unwrap().name, "Text 2");
        document.layer_mut(text).unwrap().visible = false;
        assert_eq!(document.layer_at(point), Some(document.layers()[0].id));
    }

    #[test]
    fn resizing_a_rotated_layer_keeps_the_opposite_corner() {
        let mut document = Document::demo();
        let layer = document.layer_mut(1).unwrap();
        layer.rotation = 30.0;
        let before = layer.corners();
        layer.resize(2, before[0] + (before[2] - before[0]) * 2.0);
        assert!((layer.corners()[0] - before[0]).length() < 0.01);
        assert!((layer.rect.width() - 540.0).abs() < 0.01);
    }

    #[test]
    fn stretching_a_rotated_text_box_keeps_the_other_sides_and_the_font_size() {
        // Text that needs 1000 square pixels.
        let needed = |_: &TextLayer, width: f32| vec2(100.0, 1000.0 / width);
        for (sides, fixed, size) in [
            (vec2(1.0, 1.0), 0, vec2(258.0, 68.0)),
            (vec2(-1.0, -1.0), 2, vec2(218.0, 8.0)),
            (vec2(1.0, 0.0), 0, vec2(258.0, 1000.0 / 258.0)),
            (vec2(0.0, 1.0), 0, vec2(238.0, 68.0)),
        ] {
            let mut document = Document::demo();
            let layer = document.layer_mut(2).unwrap();
            layer.rotation = 30.0;
            let before = layer.clone();
            let offset = rotate(pos2(20.0, 30.0), Pos2::ZERO, layer.radians()).to_vec2();
            layer.stretch(sides, offset, needed);
            let off = (layer.rect.size() - size).length();
            assert!(off < 0.01, "{sides:?} {:?}", layer.rect);
            let moved = (layer.corners()[fixed] - before.corners()[fixed]).length();
            assert!(moved < 0.01, "{sides:?} {moved}");
            let (LayerKind::Text(text), LayerKind::Text(old)) = (&layer.kind, &before.kind) else {
                panic!("expected text");
            };
            assert_eq!(text.size, old.size);
            assert_eq!(text.fit_width.is_none(), sides.x != 0.0);
        }

        // Too small a box is as high as its text, and the opposite corner still stays.
        let mut document = Document::demo();
        let layer = document.layer_mut(2).unwrap();
        layer.stretch(vec2(-1.0, -1.0), vec2(188.0, 300.0), needed);
        assert_eq!(layer.rect.size(), vec2(50.0, 20.0));
        assert_eq!(layer.rect.max, pos2(254.0, 50.0));
    }

    #[test]
    fn a_text_box_fits_its_text_until_its_width_is_set() {
        let mut document = Document::demo();
        let needed = |_: &TextLayer, width: f32| vec2(width.min(100.0), 20.0);
        document.fit_text_boxes(needed);
        let rect = document.layer(2).unwrap().rect;
        assert_eq!(
            rect,
            Rect::from_min_size(pos2(85.0, 12.0), vec2(100.0, 20.0))
        );

        // The other sides grow when the lines start on the right.
        let layer = document.layer_mut(2).unwrap();
        if let LayerKind::Text(text) = &mut layer.kind {
            text.align = TextAlign::Right;
        }
        document.fit_text_boxes(|_, _| vec2(500.0, 20.0));
        let rect = document.layer(2).unwrap().rect;
        assert_eq!(rect.right(), 185.0);
        assert!((rect.width() - 270.0 * 0.88).abs() < 0.01, "{rect:?}");

        let layer = document.layer_mut(2).unwrap();
        layer.stretch(Vec2::X, Vec2::X * -37.6, needed);
        document.fit_text_boxes(needed);
        let width = document.layer(2).unwrap().rect.width();
        assert!((width - 200.0).abs() < 0.01, "{width}");
    }

    #[test]
    fn changing_the_size_of_a_rotated_layer_keeps_the_anchor() {
        let mut document = Document::demo();
        let layer = document.layer_mut(2).unwrap();
        layer.rotation = 30.0;
        let before = layer.corners();
        layer.set_size(vec2(238.0, 80.0), Vec2::ZERO);
        assert!((layer.corners()[0] - before[0]).length() < 0.01);
        assert!((layer.corners()[1] - before[1]).length() < 0.01);
        assert!((layer.rect.height() - 80.0).abs() < 0.01);
    }

    #[test]
    fn shapes_are_named_and_hit_like_they_look() {
        let mut document = Document::demo();
        let rect = Rect::from_min_size(pos2(100.0, 100.0), Vec2::splat(60.0));
        let id = document.add_shape(ShapeStyle::default(), rect);
        document.add_shape(ShapeStyle::default(), rect.translate(vec2(90.0, 0.0)));
        assert_eq!(names(&document)[3..], ["Circle", "Circle 2"]);
        assert_eq!(document.layer_at(rect.center()), Some(id));
        let corner = rect.min + vec2(3.0, 3.0);
        assert_eq!(document.layer_at(corner), Some(1));

        document.set_shape_kind(id, ShapeKind::Rectangle);
        assert_eq!(names(&document)[3..], ["Rectangle", "Circle 2"]);
        assert_eq!(document.layer_at(corner), Some(id));
        document.set_shape_kind(id, ShapeKind::Rectangle);
        assert_eq!(names(&document)[3], "Rectangle");
    }

    #[test]
    fn shapes_are_drawn_in_every_direction() {
        let start = pos2(50.0, 50.0);
        let rect = drawn_rect(start, pos2(20.0, 90.0), false);
        assert_eq!(rect, Rect::from_min_max(pos2(20.0, 50.0), pos2(50.0, 90.0)));
        let rect = drawn_rect(start, pos2(20.0, 90.0), true);
        assert_eq!(rect, Rect::from_min_max(pos2(10.0, 50.0), pos2(50.0, 90.0)));
        // A flat one can still be grabbed.
        let rect = drawn_rect(start, pos2(90.0, 50.0), false);
        assert_eq!(rect.size(), vec2(40.0, MIN_SIDE));
    }

    #[test]
    fn stretching_a_shape_keeps_the_other_corner() {
        let mut document = Document::demo();
        let rect = Rect::from_min_size(pos2(100.0, 100.0), Vec2::splat(60.0));
        let id = document.add_shape(ShapeStyle::default(), rect);
        let layer = document.layer_mut(id).unwrap();
        let needed = |_: &TextLayer, _: f32| panic!("a shape has no text");
        layer.stretch(vec2(1.0, 1.0), vec2(30.0, -20.0), needed);
        assert_eq!(layer.rect, Rect::from_min_size(rect.min, vec2(90.0, 40.0)));
        layer.stretch(vec2(-1.0, 0.0), vec2(500.0, 0.0), needed);
        assert_eq!(layer.rect.size(), vec2(MIN_SIDE, 40.0));
        assert_eq!(layer.rect.right(), 190.0);
    }

    #[test]
    fn locked_layers_do_not_align() {
        let mut document = Document::demo();
        document.apply(2, LayerAction::ToggleLock);
        let before = document.layer(2).unwrap().rect;
        document.align(2, CanvasAlign::Bottom);
        assert_eq!(document.layer(2).unwrap().rect, before);
        document.apply(2, LayerAction::ToggleLock);
        document.align(2, CanvasAlign::Bottom);
        assert_eq!(document.layer(2).unwrap().rect.bottom(), 300.0);
    }
}
