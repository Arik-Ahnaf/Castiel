//! Draws the meme, for both the preview and the exported image.
//!
//! Both paint the layers with the same code, as egui shapes. The graphics card draws
//! them for the preview, and [`super::raster`] does the same for export, at the full
//! size of the canvas and without needing a window.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    Align, Color32, ColorImage, Context, FontDefinitions, Galley, Image, ImageData, Mesh, Painter,
    Pos2, RawInput, Rect, Shape, Style, TextureId, Vec2, pos2, vec2,
};
use eframe::emath::{Rot2, TSTransform};
use eframe::epaint::{Primitive, TextShape, textures::TexturesDelta};
use egui_system_font_provider::SystemFontProvider;
use image::RgbImage;

use super::document::{ImageLayer, ImageSource, TextAlign, TextLayer, rotate};
use super::picture::MAX_SIDE;
use super::{Document, Layer, LayerKind, raster, shape};

/// The largest texture used for export. No graphics card is involved, so this only
/// limits how much memory the letters can take.
const MAX_TEXTURE_SIDE: usize = MAX_SIDE;
/// The largest font used for zooming in, in physical pixels. Larger letters are stretched,
/// because they take much memory, and egui doesn't draw any above 1024 pixels.
const MAX_ZOOMED_FONT: f32 = 512.0;

/// Converts between canvas pixels and the screen.
#[derive(Clone, Copy)]
pub struct View {
    origin: Pos2,
    pub scale: f32,
    /// How much larger the canvas is shown than it needs to be visible as a whole.
    zoom: f32,
}

impl View {
    /// Shows canvas pixels as they are, for export.
    const FULL_SIZE: Self = Self {
        origin: Pos2::ZERO,
        scale: 1.0,
        zoom: 1.0,
    };

    /// Shows the whole canvas in the middle of `region`.
    pub fn fit(canvas: Vec2, region: Rect) -> Self {
        Self::zoomed(canvas, region, 1.0, Vec2::splat(0.5))
    }

    /// Shows the canvas `zoom` times as large as [`Self::fit`]. `center` is the point in the
    /// middle of `region`, as a fraction of the canvas.
    pub fn zoomed(canvas: Vec2, region: Rect, zoom: f32, center: Vec2) -> Self {
        let scale = (region.size() / canvas).min_elem().max(0.01) * zoom;
        Self {
            origin: region.center() - canvas * scale * center,
            scale,
            zoom,
        }
    }

    /// The scale to prepare text and vector images at, before they are stretched to `scale`.
    /// While zooming, it only changes when the size has doubled. Otherwise each frame would
    /// need new letters, which quickly fill the memory for them.
    fn detail_scale(self) -> f32 {
        self.scale / self.zoom * self.zoom.log2().ceil().exp2()
    }

    /// Like [`Self::detail_scale`], but limits the size of the letters.
    fn text_scale(self, text_size: f32, pixels_per_point: f32) -> f32 {
        let largest = MAX_ZOOMED_FONT / (text_size * pixels_per_point);
        self.detail_scale().min(largest.max(self.scale / self.zoom))
    }

    /// The size of the font in the field for typing, which can't be stretched.
    pub fn text_field_size(self, text_size: f32, pixels_per_point: f32) -> f32 {
        let scale = self.text_scale(text_size, pixels_per_point);
        text_size * scale.min(self.scale)
    }

    pub fn to_screen(self, point: Pos2) -> Pos2 {
        self.origin + point.to_vec2() * self.scale
    }

    pub fn to_canvas(self, point: Pos2) -> Pos2 {
        ((point - self.origin) / self.scale).to_pos2()
    }

    pub fn rect(self, rect: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(rect.min), self.to_screen(rect.max))
    }
}

/// Everything needed to draw a meme on another thread.
pub struct Snapshot {
    document: Document,
    fonts: FontDefinitions,
    style: Arc<Style>,
}

impl Snapshot {
    /// Uses the fonts of `ctx` and its way of smoothing them, to match the preview.
    pub fn new(ctx: &Context, document: &Document) -> Self {
        Self {
            document: document.clone(),
            fonts: ctx.fonts(|fonts| fonts.definitions().clone()),
            style: ctx.global_style(),
        }
    }

    /// Draws the visible layers on white, at the full size of the canvas.
    pub fn render(&self) -> Result<RgbImage, String> {
        let size = self.document.size.round().max(Vec2::splat(1.0));
        let canvas = Rect::from_min_size(Pos2::ZERO, size);

        let ctx = Context::default();
        egui_extras::install_image_loaders(&ctx);
        ctx.add_font_provider(Arc::new(SystemFontProvider::new()));
        ctx.set_fonts(self.fonts.clone());
        ctx.set_global_style(self.style.clone());

        let mut textures = HashMap::new();
        loop {
            let input = RawInput {
                screen_rect: Some(canvas),
                max_texture_side: Some(MAX_TEXTURE_SIDE),
                ..Default::default()
            };
            let mut result = Ok(());
            let output = ctx.run_ui(input, |ui| {
                let painter = ui.painter().with_clip_rect(canvas);
                let layers = self.document.layers().iter();
                result = layers
                    .filter(|layer| layer.visible)
                    .try_for_each(|layer| paint_layer(&painter, layer, View::FULL_SIZE));
            });
            update_textures(&mut textures, output.textures_delta);
            match result {
                Ok(()) => {
                    let mut image =
                        RgbImage::from_pixel(size.x as u32, size.y as u32, image::Rgb([255; 3]));
                    for primitive in ctx.tessellate(output.shapes, output.pixels_per_point) {
                        if let Primitive::Mesh(mesh) = primitive.primitive
                            && let Some(texture) = textures.get(&mesh.texture_id)
                        {
                            raster::draw_mesh(&mut image, &mesh, texture);
                        }
                    }
                    return Ok(image);
                }
                Err(ImageError::Loading) => std::thread::sleep(Duration::from_millis(5)),
                Err(ImageError::Failed(error)) => return Err(error),
            }
        }
    }
}

fn update_textures(textures: &mut HashMap<TextureId, ColorImage>, mut delta: TexturesDelta) {
    for (id, changes) in std::mem::take(&mut delta.set) {
        for change in changes {
            let ImageData::Color(patch) = change.image;
            let Some([left, top]) = change.pos else {
                textures.insert(id, Arc::unwrap_or_clone(patch));
                continue;
            };
            if let Some(texture) = textures.get_mut(&id) {
                for y in 0..patch.height() {
                    for x in 0..patch.width() {
                        texture[(left + x, top + y)] = patch[(x, y)];
                    }
                }
            }
        }
    }
}

/// Why an image layer could not be painted.
#[derive(Debug)]
pub enum ImageError {
    Loading,
    Failed(String),
}

pub fn paint_layer(painter: &Painter, layer: &Layer, view: View) -> Result<(), ImageError> {
    let mut painter = painter.clone();
    painter.multiply_opacity(layer.opacity / 100.0);
    match &layer.kind {
        LayerKind::Text(text) => {
            paint_text(&painter, layer, text, view);
            Ok(())
        }
        LayerKind::Image(image) => paint_image(&painter, layer, image, view),
        LayerKind::Shape(shape) => {
            shape::paint(&painter, layer, shape, view);
            Ok(())
        }
    }
}

fn paint_image(
    painter: &Painter,
    layer: &Layer,
    image: &ImageLayer,
    view: View,
) -> Result<(), ImageError> {
    let rect = view.rect(layer.rect);
    let mut uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    if image.flip_horizontal {
        std::mem::swap(&mut uv.min.x, &mut uv.max.x);
    }
    if image.flip_vertical {
        std::mem::swap(&mut uv.min.y, &mut uv.max.y);
    }
    let id = match &image.source {
        ImageSource::Bundled { uri, bytes } => Image::from_bytes(*uri, *bytes)
            .load_for_size(painter.ctx(), bundled_size(painter, layer, view))
            .map_err(|error| ImageError::Failed(error.to_string()))?
            .texture_id()
            .ok_or(ImageError::Loading)?,
        ImageSource::Picture(picture) => picture
            .texture(painter.ctx(), rect.size() * painter.pixels_per_point())
            .id(),
    };
    let mut mesh = Mesh::with_texture(id);
    mesh.add_rect_with_uv(rect, uv, Color32::WHITE);
    mesh.rotate(Rot2::from_angle(layer.radians()), rect.center());
    painter.add(Shape::mesh(mesh));
    Ok(())
}

/// The size to draw a bundled vector image at, which has to fit in a texture.
fn bundled_size(painter: &Painter, layer: &Layer, view: View) -> Vec2 {
    let size = layer.rect.size() * view.detail_scale();
    let max_side = painter.ctx().input(|input| input.max_texture_side) as f32;
    let largest = max_side / painter.pixels_per_point();
    size * (largest / size.max_elem()).min(1.0)
}

fn paint_text(painter: &Painter, layer: &Layer, text: &TextLayer, view: View) {
    let rect = view.rect(layer.rect);
    let size = text.size * view.scale;
    let scale = view.text_scale(text.size, painter.pixels_per_point());
    let width = layer.rect.width() * scale;
    let mut galley = layout_text(painter, text, text.size * scale, width);
    if scale != view.scale {
        let mut shape = TextShape::new(Pos2::ZERO, galley, Color32::PLACEHOLDER);
        shape.transform(TSTransform::from_scaling(view.scale / scale));
        galley = shape.galley;
    }
    let x = match horizontal_align(text.align) {
        Align::Min => rect.left(),
        Align::Center => rect.center().x,
        Align::Max => rect.right(),
    };
    let top_left = pos2(x, rect.center().y - galley.size().y / 2.0);

    let stamp = |offset: Vec2, color: Color32| {
        let mut shape = TextShape::new(
            rotate(top_left + offset, rect.center(), layer.radians()),
            galley.clone(),
            color,
        );
        shape.angle = layer.radians();
        painter.add(shape);
    };

    // egui can't stroke text, so the outline is made of copies around the fill.
    let boldness = if text.bold { size * 0.03 } else { 0.0 };
    let outline = text.outline_width * view.scale;
    if outline > 0.0 {
        // Zooming in would show the steps between them.
        let copies = 24 * view.zoom.ceil().min(8.0) as usize;
        for step in 0..copies {
            let angle = step as f32 / copies as f32 * std::f32::consts::TAU;
            stamp((outline + boldness) * Vec2::angled(angle), text.outline);
        }
    }
    if text.bold {
        for step in 0..8 {
            let angle = step as f32 / 8.0 * std::f32::consts::TAU;
            stamp(boldness * Vec2::angled(angle), text.fill);
        }
    }
    stamp(Vec2::ZERO, text.fill);
}

/// The size a text box needs for its lines and their outline when they wrap at `width`, in
/// canvas pixels. A box of this size breaks the lines in the same places.
pub fn text_box_size(painter: &Painter, text: &TextLayer, width: f32, view: View) -> Vec2 {
    let galley = layout_text(painter, text, text.size * view.scale, width * view.scale);
    let first_line = galley.rows.first().map_or(0.0, |row| row.height());
    let height =
        TextLayer::line_box_height(text.size) + (galley.size().y - first_line) / view.scale;

    // The breaks come from this layout. Spaces at the end of a line count for them, too.
    let (reference, reference_size) = reference_layout(painter, text, text.size, width);
    let ends = reference.rows.iter().filter_map(|row| row.glyphs.last());
    let widest = ends.map(|glyph| glyph.max_x()).fold(0.0, f32::max);
    // Without an outline, there still has to be room for rounding.
    let edge = text.outline_width.max(text.size * 0.1);
    let width = widest / reference_size * text.size + 2.0 * edge;
    vec2(width, height)
}

/// The lines of a text that is `size` large and wraps at `width`, laid out at a fixed size,
/// which is also returned.
fn reference_layout(
    painter: &Painter,
    text: &TextLayer,
    size: f32,
    width: f32,
) -> (Arc<Galley>, f32) {
    const REFERENCE_PIXELS: f32 = 32.0;

    let reference_size = REFERENCE_PIXELS / painter.pixels_per_point();
    let format = text_format(text, reference_size);
    let mut job = LayoutJob::single_section(text.text.clone(), format);
    job.wrap.max_width = width / size * reference_size;
    (painter.layout_job(job), reference_size)
}

/// Lays the text out at `size`, with the same line breaks at every size.
///
/// egui rounds letters to whole pixels, so a line that just fits at one zoom level may
/// wrap at another. The breaks therefore come from a layout at a fixed size.
fn layout_text(painter: &Painter, text: &TextLayer, size: f32, width: f32) -> Arc<Galley> {
    let (reference, _) = reference_layout(painter, text, size, width);
    let format = text_format(text, size);
    let mut job = LayoutJob {
        halign: horizontal_align(text.align),
        ..Default::default()
    };
    for (index, row) in reference.rows.iter().enumerate() {
        let is_last = index + 1 == reference.rows.len();
        let wraps = !row.ends_with_newline && !is_last;
        let mut line = row.text();
        if text.align == TextAlign::Justify && wraps {
            append_justified(painter, &mut job, line.trim_end(), &format, width);
            line.clear();
        }
        if !is_last {
            line.push('\n');
        }
        job.append(&line, 0.0, format.clone());
    }
    painter.layout_job(job)
}

/// Adds a line that is stretched to `width` between its words, or between its letters
/// if it is a single word.
fn append_justified(
    painter: &Painter,
    job: &mut LayoutJob,
    line: &str,
    format: &TextFormat,
    width: f32,
) {
    let natural = LayoutJob::single_section(line.to_owned(), format.clone());
    let missing = (width - painter.layout_job(natural).size().x).max(0.0);
    let words: Vec<&str> = line.split_inclusive(' ').collect();
    if words.len() > 1 {
        let gap = missing / (words.len() - 1) as f32;
        for (index, word) in words.into_iter().enumerate() {
            job.append(word, if index == 0 { 0.0 } else { gap }, format.clone());
        }
    } else {
        let mut format = format.clone();
        format.extra_letter_spacing = missing / (line.chars().count().max(2) - 1) as f32;
        job.append(line, 0.0, format);
    }
}

/// Where lines that aren't stretched go.
pub fn horizontal_align(align: TextAlign) -> Align {
    match align {
        TextAlign::Left | TextAlign::Justify => Align::Min,
        TextAlign::Center => Align::Center,
        TextAlign::Right => Align::Max,
    }
}

fn text_format(text: &TextLayer, size: f32) -> TextFormat {
    TextFormat {
        font_id: text.font.id(size),
        color: Color32::PLACEHOLDER,
        italics: text.italic,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{LayerAction, ShapeKind, ShapeStyle};
    use crate::fonts::FontChoice;

    fn render(document: &Document) -> RgbImage {
        let ctx = Context::default();
        crate::fonts::install(&ctx, FontChoice::BuiltIn);
        Snapshot::new(&ctx, document).render().unwrap()
    }

    #[test]
    fn hidden_layers_are_not_exported() {
        let mut document = Document::demo();
        let all = render(&document);
        for id in [1, 2, 3] {
            document.layer_mut(id).unwrap().visible = false;
        }
        let none = render(&document);
        assert!(none.pixels().all(|pixel| pixel.0 == [255; 3]));

        document.layer_mut(1).unwrap().visible = true;
        let cat = render(&document);
        assert_eq!(cat.get_pixel(100, 150).0, [0xCD, 0xC5, 0xF7]);
        assert_ne!(cat, all);
        // The captions only change their own part.
        assert_eq!(cat.get_pixel(100, 150), all.get_pixel(100, 150));
    }

    #[test]
    fn layer_order_and_opacity_are_exported() {
        let mut document = Document::demo();
        document.apply(1, LayerAction::PushToFront);
        let covered = render(&document);
        document.layer_mut(1).unwrap().opacity = 50.0;
        let half = render(&document);
        assert_ne!(covered, half);
        // Half of the cat's color over white.
        let pixel = half.get_pixel(100, 150).0;
        for (value, expected) in pixel.into_iter().zip([0xE6_u8, 0xE2, 0xFB]) {
            assert!(value.abs_diff(expected) <= 1, "{pixel:?}");
        }
    }

    #[test]
    fn shapes_are_exported_with_an_outline_inside_their_box() {
        let mut document = Document::new(Vec2::splat(270.0));
        let rect = Rect::from_min_max(pos2(50.0, 60.0), pos2(150.0, 200.0));
        let style = ShapeStyle {
            kind: ShapeKind::Rectangle,
            ..Default::default()
        };
        let id = document.add_shape(style, rect);
        let image = render(&document);
        let (fill, outline) = ([0xFC, 0xEB, 0xB0], [0x3F, 0x38, 0x57]);
        for (x, expected) in [
            (49, [255; 3]),
            (50, outline),
            (52, outline),
            (53, fill),
            (100, fill),
            (146, fill),
            (147, outline),
            (149, outline),
            (150, [255; 3]),
        ] {
            assert_eq!(image.get_pixel(x, 100).0, expected, "{x}");
        }

        // The outline doesn't show through a see-through shape.
        document.layer_mut(id).unwrap().opacity = 50.0;
        let pixel = render(&document).get_pixel(100, 130).0;
        for (value, color) in pixel.into_iter().zip(fill) {
            let expected = (f32::from(color) + 255.0) / 2.0;
            assert!((f32::from(value) - expected).abs() <= 1.0, "{pixel:?}");
        }
    }

    #[test]
    fn a_large_canvas_is_exported_at_full_size() {
        let mut document = Document::demo();
        document.size *= 10.0;
        for id in [1, 2, 3] {
            let layer = document.layer_mut(id).unwrap();
            layer.rect = Rect::from_min_max(
                (layer.rect.min.to_vec2() * 10.0).to_pos2(),
                (layer.rect.max.to_vec2() * 10.0).to_pos2(),
            );
            if let LayerKind::Text(text) = &mut layer.kind {
                text.size *= 10.0;
                text.outline_width *= 10.0;
            }
        }
        let image = render(&document);
        assert_eq!(image.dimensions(), (2700, 3000));
        assert_eq!(image.get_pixel(1000, 1500).0, [0xCD, 0xC5, 0xF7]);
    }

    #[test]
    fn a_fitting_box_breaks_the_text_in_the_same_places() {
        let document = Document::demo();
        let LayerKind::Text(text) = &document.layer(2).unwrap().kind else {
            panic!("expected text");
        };
        let mut text = text.clone();
        let ctx = Context::default();
        crate::fonts::install(&ctx, FontChoice::BuiltIn);
        let output = ctx.run_ui(RawInput::default(), |ui| {
            for content in [
                "Text",
                "When it works on the very first try  and nobody knows",
            ] {
                text.text = content.to_owned();
                for largest in (40..700).step_by(3).map(|width| width as f32) {
                    let rows = |width| -> Vec<String> {
                        let galley = layout_text(ui.painter(), &text, text.size, width);
                        galley.rows.iter().map(|row| row.text()).collect()
                    };
                    let needed = text_box_size(ui.painter(), &text, largest, View::FULL_SIZE);
                    assert_eq!(rows(needed.x.min(largest)), rows(largest), "{largest}");
                }
            }
        });
        output.drop_without_applying_deltas();
    }

    #[test]
    fn text_breaks_in_the_same_places_at_every_size() {
        let mut document = Document::demo();
        let LayerKind::Text(text) = &mut document.layer_mut(2).unwrap().kind else {
            panic!("expected text");
        };
        text.text = "When it works on the very first try and nobody knows why it did".to_owned();
        let mut text = text.clone();

        let ctx = Context::default();
        crate::fonts::install(&ctx, FontChoice::BuiltIn);
        let output = ctx.run_ui(RawInput::default(), |ui| {
            for align in [TextAlign::Center, TextAlign::Justify] {
                text.align = align;
                for width in (40..400).step_by(3).map(|width| width as f32) {
                    let layout =
                        |scale| layout_text(ui.painter(), &text, text.size * scale, width * scale);
                    let breaks = |galley: &Galley| -> Vec<String> {
                        let rows = galley.rows.iter();
                        rows.map(|row| row.text().trim_end().to_owned()).collect()
                    };
                    let expected = breaks(&layout(1.0));
                    for scale in [0.31, 0.77, 2.0, 6.3] {
                        let galley = layout(scale);
                        assert_eq!(breaks(&galley), expected, "{width} at {scale}");
                        if align == TextAlign::Justify {
                            // Every line of several words but the last fills the box, give or take rounding.
                            for row in galley.rows.iter().rev().skip(1) {
                                let line = row.text().trim_end().to_owned();
                                if line.contains(' ') {
                                    let trimmed = line.chars().count();
                                    let right = row.glyphs[trimmed - 1].max_x();
                                    let off = (right - width * scale).abs();
                                    assert!(off < 2.0 + 0.05 * text.size * scale, "{off}");
                                }
                            }
                        }
                    }
                }
            }
        });
        output.drop_without_applying_deltas();
    }
}
