//! The meme being edited: a canvas and its layers. Nothing here draws anything.

use eframe::egui::{Color32, Pos2, Rect, Vec2, pos2, vec2};

use crate::fonts::FontChoice;

pub type LayerId = u64;

#[derive(Clone, Debug)]
pub struct Document {
    pub size: Vec2,
    /// From back to front.
    layers: Vec<Layer>,
    next_id: LayerId,
}

#[derive(Clone, Debug)]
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

#[derive(Clone, Debug)]
pub enum LayerKind {
    Text(TextLayer),
    Image(ImageLayer),
}

#[derive(Clone, Debug)]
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
}

#[derive(Clone, Debug)]
pub struct ImageLayer {
    pub uri: &'static str,
    pub bytes: &'static [u8],
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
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

    /// Scales the layer, text included, so that `corner` follows `pointer`.
    /// The opposite corner stays where it is.
    pub fn resize(&mut self, corner: usize, pointer: Pos2) {
        const MIN_SIDE: f32 = 8.0;
        let anchor = self.corners()[(corner + 2) % 4];
        let to_corner = self.corners()[corner] - anchor;
        // Project the pointer on the diagonal, which keeps the proportions.
        let scale = (pointer - anchor).dot(to_corner) / to_corner.length_sq();
        let scale = scale.max(MIN_SIDE / self.rect.size().min_elem());

        self.rect =
            Rect::from_center_size(anchor + to_corner * scale / 2.0, self.rect.size() * scale);
        if let LayerKind::Text(text) = &mut self.kind {
            text.size *= scale;
            text.outline_width *= scale;
        }
    }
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
                uri: "bytes://demo/cat.svg",
                bytes: include_bytes!("../../assets/demo/cat.svg"),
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
            .find(|layer| layer.visible && layer.contains(point))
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

    /// Adds a caption centered on a point on the canvas.
    pub fn add_text(&mut self, text: &str, font: FontChoice, center: Pos2) -> LayerId {
        let size = (self.size.x * 24.0 / 270.0).max(8.0);
        let rect = Rect::from_center_size(center, vec2(self.size.x * 0.88, size * 1.6));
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
            }),
        )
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
        let layer = document.layer_mut(2).unwrap();
        layer.rotation = 30.0;
        let before = layer.corners();
        layer.resize(2, before[0] + (before[2] - before[0]) * 2.0);
        assert!((layer.corners()[0] - before[0]).length() < 0.01);
        assert!((layer.rect.width() - 476.0).abs() < 0.01);
        let LayerKind::Text(text) = &layer.kind else {
            panic!("expected text");
        };
        assert!((text.size - 48.0).abs() < 0.01);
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
