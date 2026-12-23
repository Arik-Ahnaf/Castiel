//! Draws egui's triangles into an image, the way the graphics card does for the preview.

use eframe::egui::{Color32, ColorImage, Mesh, Pos2};
use image::{Rgb, RgbImage};

/// Positions are rounded to 1/256 pixel, so that triangles that share an edge
/// neither overlap nor leave a gap.
const SUBPIXELS: f32 = 256.0;

/// Draws `mesh` over `target`. Blends like egui's shaders: with premultiplied alpha,
/// and without converting to linear colors.
pub fn draw_mesh(target: &mut RgbImage, mesh: &Mesh, texture: &ColorImage) {
    for triangle in mesh.indices.as_chunks::<3>().0 {
        let vertices = triangle.map(|index| {
            let vertex = &mesh.vertices[index as usize];
            Vertex {
                x: (vertex.pos.x * SUBPIXELS).round() as i64,
                y: (vertex.pos.y * SUBPIXELS).round() as i64,
                uv: vertex.uv,
                color: vertex.color,
            }
        });
        draw_triangle(target, vertices, texture);
    }
}

#[derive(Clone, Copy)]
struct Vertex {
    /// In subpixels.
    x: i64,
    y: i64,
    uv: Pos2,
    color: Color32,
}

fn draw_triangle(target: &mut RgbImage, mut vertices: [Vertex; 3], texture: &ColorImage) {
    let mut area = edge(vertices[0], vertices[1], vertices[2].x, vertices[2].y);
    if area == 0 {
        return;
    }
    if area < 0 {
        vertices.swap(1, 2);
        area = -area;
    }
    let [a, b, c] = vertices;
    let one = SUBPIXELS as i64;
    let limits = |min: i64, max: i64, size: u32| {
        let first = min.div_euclid(one).max(0);
        let last = max.div_euclid(one).min(i64::from(size) - 1);
        first..=last
    };
    let columns = limits(a.x.min(b.x).min(c.x), a.x.max(b.x).max(c.x), target.width());
    let rows = limits(
        a.y.min(b.y).min(c.y),
        a.y.max(b.y).max(c.y),
        target.height(),
    );

    // Each edge lies opposite the vertex whose weight it gives.
    let edges = [(b, c), (c, a), (a, b)];
    // A pixel exactly on an edge belongs to the triangle right of or below it only.
    let bias = edges.map(|(from, to)| {
        let top_left = to.y < from.y || (to.y == from.y && to.x > from.x);
        if top_left { 0 } else { -1 }
    });
    let [color_a, color_b, color_c] = vertices.map(|vertex| vertex.color.to_array());
    let flat = (color_a == color_b && color_b == color_c).then(|| color_a.map(f32::from));

    for y in rows {
        for x in columns.clone() {
            let (center_x, center_y) = (x * one + one / 2, y * one + one / 2);
            let weights = edges.map(|(from, to)| edge(from, to, center_x, center_y));
            if (0..3).any(|i| weights[i] + bias[i] < 0) {
                continue;
            }
            let [wa, wb, wc] = weights.map(|weight| weight as f32 / area as f32);
            let texel = sample(
                texture,
                wa * a.uv.x + wb * b.uv.x + wc * c.uv.x,
                wa * a.uv.y + wb * b.uv.y + wc * c.uv.y,
            );
            // Most of a letter's rectangle is empty.
            if texel == [0.0; 4] {
                continue;
            }
            let color = flat.unwrap_or_else(|| {
                std::array::from_fn(|i| {
                    wa * f32::from(color_a[i])
                        + wb * f32::from(color_b[i])
                        + wc * f32::from(color_c[i])
                })
            });
            blend(
                target.get_pixel_mut(x as u32, y as u32),
                std::array::from_fn(|i| texel[i] * color[i] / 255.0),
            );
        }
    }
}

/// Twice the area of the triangle. Positive when the point is right of the edge.
fn edge(from: Vertex, to: Vertex, x: i64, y: i64) -> i64 {
    (to.x - from.x) * (y - from.y) - (to.y - from.y) * (x - from.x)
}

/// Mixes the four nearest texels. Colors go from 0 to 255.
fn sample(texture: &ColorImage, u: f32, v: f32) -> [f32; 4] {
    let (pixels, stride) = (texture.pixels(), texture.width());
    let locate = |position: f32, size: usize| {
        let last = size - 1;
        let position = (position * size as f32 - 0.5).clamp(0.0, last as f32);
        let first = position as usize;
        (first, (first + 1).min(last), position.fract())
    };
    let (left, right, x) = locate(u, texture.width());
    let (top, bottom, y) = locate(v, texture.height());
    let texel = |x: usize, y: usize| pixels[y * stride + x].to_array().map(f32::from);
    let (top_left, top_right) = (texel(left, top), texel(right, top));
    let (bottom_left, bottom_right) = (texel(left, bottom), texel(right, bottom));
    std::array::from_fn(|i| {
        let top = top_left[i] + (top_right[i] - top_left[i]) * x;
        let bottom = bottom_left[i] + (bottom_right[i] - bottom_left[i]) * x;
        top + (bottom - top) * y
    })
}

fn blend(pixel: &mut Rgb<u8>, [r, g, b, alpha]: [f32; 4]) {
    let keep = 1.0 - alpha / 255.0;
    for (old, new) in pixel.0.iter_mut().zip([r, g, b]) {
        *old = (new + f32::from(*old) * keep).round() as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Rect, pos2};

    fn draw(rect: Rect, radians: f32, color: Color32) -> RgbImage {
        let mut image = RgbImage::from_pixel(20, 20, Rgb([255; 3]));
        let mut mesh = Mesh::default();
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        mesh.add_rect_with_uv(rect, uv, color);
        mesh.rotate(eframe::emath::Rot2::from_angle(radians), rect.center());
        draw_mesh(
            &mut image,
            &mesh,
            &ColorImage::filled([2, 2], Color32::WHITE),
        );
        image
    }

    #[test]
    fn the_triangles_of_a_rectangle_do_not_overlap() {
        let half = Color32::from_black_alpha(128);
        let rect = Rect::from_min_max(pos2(4.0, 5.0), pos2(14.0, 11.0));
        let image = draw(rect, 0.0, half);
        for (x, y, pixel) in image.enumerate_pixels() {
            let inside = (4..14).contains(&x) && (5..11).contains(&y);
            assert_eq!(pixel.0, [if inside { 127 } else { 255 }; 3], "{x}, {y}");
        }

        // Every pixel is blended once at an angle, too.
        for step in 1..12 {
            let image = draw(rect, step as f32 * 0.5, half);
            assert!(image.pixels().all(|pixel| matches!(pixel.0[0], 127 | 255)));
            let covered = image.pixels().filter(|pixel| pixel.0[0] == 127).count();
            assert!((50..=70).contains(&covered), "{covered}");
        }
    }

    #[test]
    fn shapes_are_cut_off_at_the_edges_of_the_image() {
        let rect = Rect::from_min_max(pos2(-500.0, -500.0), pos2(500.0, 500.0));
        let image = draw(rect, 0.3, Color32::RED);
        assert!(image.pixels().all(|pixel| pixel.0 == [255, 0, 0]));
    }
}
