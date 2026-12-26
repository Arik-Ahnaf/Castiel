//! Basic shapes: where their edges are, and how they are drawn.

use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Vec2, lerp, pos2, vec2};

use super::Layer;
use super::document::rotate;
use super::render::View;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShapeKind {
    #[default]
    Circle,
    Rectangle,
    Triangle,
    Star,
}

/// The kind and colors of a shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeStyle {
    pub kind: ShapeKind,
    pub fill: Color32,
    pub outline: Color32,
}

impl Default for ShapeStyle {
    fn default() -> Self {
        Self {
            kind: ShapeKind::default(),
            fill: Color32::from_rgb(0xFC, 0xEB, 0xB0),
            outline: Color32::from_rgb(0x3F, 0x38, 0x57),
        }
    }
}

/// What the next shape starts with: the properties that were changed last.
#[derive(Clone, Copy, Default)]
pub struct NextShape {
    pub style: ShapeStyle,
    /// `None` fits the size of the canvas.
    pub outline_width: Option<f32>,
    pub opacity: Option<f32>,
}

/// A shape that fills the layer's box. The outline is inside of its edge.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeLayer {
    pub style: ShapeStyle,
    pub outline_width: f32,
}

impl ShapeKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Circle => "Circle",
            Self::Rectangle => "Rectangle",
            Self::Triangle => "Triangle",
            Self::Star => "Star",
        }
    }

    /// Whether a point is on the shape that fills `rect`.
    pub fn contains(self, rect: Rect, point: Pos2) -> bool {
        match self {
            Self::Circle => ((point - rect.center()) / (rect.size() / 2.0)).length_sq() <= 1.0,
            Self::Rectangle => rect.contains(point),
            Self::Triangle | Self::Star => {
                let corners = self.corners(rect);
                let previous = corners.iter().cycle().skip(corners.len() - 1);
                // Inside, a line to the right crosses the edge an odd number of times.
                let crossed = corners.iter().zip(previous).filter(|(a, b)| {
                    (a.y > point.y) != (b.y > point.y)
                        && point.x < lerp(a.x..=b.x, (point.y - a.y) / (b.y - a.y))
                });
                crossed.count() % 2 == 1
            }
        }
    }

    /// The corners clockwise from the top. A circle has none.
    fn corners(self, rect: Rect) -> Vec<Pos2> {
        /// How far the inner corners of a star are from its center, compared to the outer ones.
        const INNER: f32 = 0.5;

        match self {
            Self::Circle => Vec::new(),
            Self::Rectangle => vec![
                rect.left_top(),
                rect.right_top(),
                rect.right_bottom(),
                rect.left_bottom(),
            ],
            Self::Triangle => vec![rect.center_top(), rect.right_bottom(), rect.left_bottom()],
            Self::Star => {
                let (width, height) = (18_f32.to_radians().cos(), 36_f32.to_radians().cos());
                let corner = |step: u8| {
                    let radius = if step.is_multiple_of(2) { 1.0 } else { INNER };
                    let point = radius * Vec2::angled((f32::from(step) * 36.0 - 90.0).to_radians());
                    let x = (point.x / width + 1.0) / 2.0;
                    let y = (point.y + 1.0) / (height + 1.0);
                    rect.min + rect.size() * vec2(x, y)
                };
                (0..10).map(corner).collect()
            }
        }
    }

    /// A point inside from which the whole edge can be seen, and which stays inside while the
    /// edge is moved towards it.
    fn center(self, rect: Rect) -> Pos2 {
        match self {
            Self::Circle | Self::Rectangle => rect.center(),
            Self::Triangle => {
                // The point with the same distance to each side.
                let side = (rect.center_top() - rect.right_bottom()).length();
                let radius = rect.area() / (rect.width() + 2.0 * side);
                pos2(rect.center().x, rect.bottom() - radius)
            }
            Self::Star => {
                let top = 1.0 / (1.0 + 36_f32.to_radians().cos());
                pos2(rect.center().x, rect.top() + rect.height() * top)
            }
        }
    }

    /// How far the edge can move inwards before it reaches the center.
    fn largest_inset(self, rect: Rect) -> f32 {
        if self == Self::Circle {
            return rect.size().min_elem() / 2.0;
        }
        let corners = self.corners(rect);
        let center = self.center(rect);
        let next = corners.iter().cycle().skip(1);
        let distances = corners
            .iter()
            .zip(next)
            .map(|(&a, &b)| (center - a).dot(inwards(a, b)));
        distances.fold(f32::INFINITY, f32::min).max(0.0)
    }

    /// The edge, moved inwards by `inset`. It always has the same number of points. A circle is
    /// made of as many as it needs to look round.
    fn edge(self, rect: Rect, inset: f32, circle_points: usize) -> Vec<Pos2> {
        /// Pointed corners would move very far outwards.
        const LONGEST: f32 = 3.0;

        if self == Self::Circle {
            let radius = rect.size() / 2.0 - Vec2::splat(inset);
            let point = |step: usize| {
                let angle = step as f32 / circle_points as f32 * std::f32::consts::TAU;
                rect.center() + radius * Vec2::angled(angle)
            };
            return (0..circle_points).map(point).collect();
        }
        let corners = self.corners(rect);
        let count = corners.len();
        let moved = |index: usize| {
            let corner = corners[index];
            let before = inwards(corners[(index + count - 1) % count], corner);
            let after = inwards(corner, corners[(index + 1) % count]);
            let mut offset = (before + after) / (1.0 + before.dot(after)).max(1e-3);
            if inset < 0.0 && offset.length() > LONGEST {
                offset = offset.normalized() * LONGEST;
            }
            corner + offset * inset
        };
        (0..count).map(moved).collect()
    }
}

/// The direction to the inside from the side between two corners, which go clockwise.
fn inwards(from: Pos2, to: Pos2) -> Vec2 {
    (to - from).normalized().rot90() * -1.0
}

/// Draws the shape as rings around its center. They don't overlap, so that a see-through
/// shape has the right colors.
pub fn paint(painter: &Painter, layer: &Layer, shape: &ShapeLayer, view: View) {
    let ShapeStyle {
        kind,
        fill,
        outline,
    } = shape.style;
    let rect = view.rect(layer.rect);
    // Colors fade into each other over one pixel, for smooth edges.
    let pixel = 1.0 / painter.pixels_per_point();
    let width = shape.outline_width * view.scale;
    let largest = kind.largest_inset(rect);
    let outline = fill.lerp_to_gamma(outline, (width / pixel).min(1.0));
    let fill = if width < largest { fill } else { outline };
    let outer = pixel / 2.0;
    let rings = [
        (-outer, Color32::TRANSPARENT),
        (outer, outline),
        ((width - outer).max(outer), outline),
        (width.max(outer) + outer, fill),
    ];

    let radius = rect.size().max_elem() / 2.0 * painter.pixels_per_point();
    // Keeps the straight lines within a tenth of a pixel of the circle.
    let circle_points = ((radius * 5.0).sqrt() * std::f32::consts::PI).ceil();
    let circle_points = circle_points.clamp(16.0, 1024.0) as usize;

    let mut mesh = Mesh::default();
    let turn = |point| rotate(point, rect.center(), layer.radians());
    for (inset, color) in rings {
        for point in kind.edge(rect, inset.min(largest), circle_points) {
            mesh.colored_vertex(turn(point), color);
        }
    }
    let count = mesh.vertices.len() / rings.len();
    let center = mesh.vertices.len() as u32;
    mesh.colored_vertex(turn(kind.center(rect)), fill);
    for index in 0..count {
        let next = (index + 1) % count;
        for ring in 0..rings.len() - 1 {
            let vertex = |ring: usize, index: usize| (ring * count + index) as u32;
            let (a, b) = (vertex(ring, index), vertex(ring, next));
            let (c, d) = (vertex(ring + 1, index), vertex(ring + 1, next));
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(b, d, c);
        }
        let last = (rings.len() - 1) * count;
        mesh.add_triangle((last + index) as u32, (last + next) as u32, center);
    }
    painter.add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [ShapeKind; 4] = [
        ShapeKind::Circle,
        ShapeKind::Rectangle,
        ShapeKind::Triangle,
        ShapeKind::Star,
    ];

    #[test]
    fn shapes_fill_their_box() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 80.0));
        for kind in ALL {
            let bounds = Rect::from_points(&kind.edge(rect, 0.0, 64));
            assert!((bounds.min - rect.min).length() < 0.01, "{kind:?}");
            assert!((bounds.max - rect.max).length() < 0.01, "{kind:?}");
            assert!(kind.contains(rect, kind.center(rect)), "{kind:?}");
            let corner = rect.min + vec2(2.0, 2.0);
            assert_eq!(kind.contains(rect, corner), kind == ShapeKind::Rectangle);
        }
        // Between the two lower arms of a star.
        let below = pos2(rect.center().x, rect.bottom() - 2.0);
        assert!(!ShapeKind::Star.contains(rect, below));
        assert!(ShapeKind::Triangle.contains(rect, below));
    }

    #[test]
    fn the_edge_stays_inside_while_it_moves_inwards() {
        for size in [vec2(100.0, 100.0), vec2(300.0, 20.0), vec2(20.0, 300.0)] {
            let rect = Rect::from_min_size(Pos2::ZERO, size);
            for kind in ALL {
                let largest = kind.largest_inset(rect);
                assert!(largest > 0.0, "{kind:?} {size:?}");
                for step in 1..=9 {
                    let inset = largest * step as f32 / 10.0;
                    for point in kind.edge(rect, inset, 64) {
                        assert!(kind.contains(rect, point), "{kind:?} {size:?} {inset}");
                    }
                }
            }
        }
    }
}
