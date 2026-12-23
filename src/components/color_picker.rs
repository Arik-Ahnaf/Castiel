//! The color picker: channel values, a hex field, a preview, and two sliders.

use eframe::egui::style::NumericColorSpace;
use eframe::egui::{
    Align, Align2, Color32, ColorImage, Context, DragValue, Event, FontId, Frame, Id, Layout, Rect,
    Response, Rgba, Role, Sense, Stroke, StrokeKind, TextEdit, TextStyle, TextureOptions, Ui,
    UiBuilder, Vec2, WidgetInfo, epaint::RectShape, lerp, pos2, remap_clamp, vec2,
};

use super::{BORDER, Glyph, RADIUS, text_size};
use crate::icons::Icon;
use crate::theme::Theme;

/// Width of the content, without the margin around it.
pub const WIDTH: f32 = 224.0;
pub const MARGIN: f32 = 8.0;

const ROW_GAP: f32 = 8.0;
const VALUE_GAP: f32 = 6.0;
const VALUE_HEIGHT: f32 = 24.0;

/// Hue, saturation and brightness of an sRGB color, each from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hsv {
    h: f32,
    s: f32,
    v: f32,
}

impl Hsv {
    /// `previous` fills in what `color` can't tell: grays have no hue, and black
    /// has no saturation either.
    fn from_color(color: Color32, previous: Self) -> Self {
        let [r, g, b] = [color.r(), color.g(), color.b()].map(|c| f32::from(c) / 255.0);
        let max = r.max(g).max(b);
        let range = max - r.min(g).min(b);
        if max == 0.0 {
            return Self { v: 0.0, ..previous };
        }
        if range == 0.0 {
            return Self {
                h: previous.h,
                s: 0.0,
                v: max,
            };
        }
        let sector = if max == r {
            ((g - b) / range).rem_euclid(6.0)
        } else if max == g {
            (b - r) / range + 2.0
        } else {
            (r - g) / range + 4.0
        };
        Self {
            h: sector / 6.0,
            s: range / max,
            v: max,
        }
    }

    fn to_color(self) -> Color32 {
        let channel = |offset: f32| {
            let k = (offset + self.h * 6.0).rem_euclid(6.0);
            let value = self.v * (1.0 - self.s * k.min(4.0 - k).clamp(0.0, 1.0));
            (value * 255.0).round() as u8
        };
        Color32::from_rgb(channel(5.0), channel(3.0), channel(1.0))
    }
}

/// What the picker remembers while it is open.
#[derive(Clone)]
struct State {
    /// The color `hsv` belongs to.
    color: Color32,
    hsv: Hsv,
    /// What is typed in the hex field while it is being edited, and the last complete color.
    hex: Option<(String, Color32)>,
}

/// Forgets what was remembered for the picker with this id. Call it when it is closed.
pub fn forget(ctx: &Context, id: Id) {
    ctx.data_mut(|data| data.remove::<State>(id));
}

pub fn color_picker(ui: &mut Ui, id: Id, color: &mut Color32) {
    let theme = Theme::of(ui.ctx());
    let mut state = ui.data(|data| data.get_temp(id)).unwrap_or(State {
        color: *color,
        hsv: Hsv::from_color(
            *color,
            Hsv {
                h: 0.0,
                s: 0.0,
                v: 0.0,
            },
        ),
        hex: None,
    });

    ui.spacing_mut().item_spacing = vec2(VALUE_GAP, ROW_GAP);
    channel_values(ui, color);
    hex_field(ui, id.with("hex"), &mut state.hex, color);

    let (rect, preview) = ui.allocate_exact_size(vec2(WIDTH, 24.0), Sense::hover());
    ui.painter().rect_filled(rect, RADIUS, *color);
    preview.on_hover_text("Selected color");

    if state.color != *color {
        state.hsv = Hsv::from_color(*color, state.hsv);
    }
    let before = state.hsv;
    saturation_brightness(ui, theme, &mut state.hsv);
    hue(ui, theme, &mut state.hsv.h);
    if state.hsv != before {
        *color = state.hsv.to_color();
        ui.ctx().request_repaint();
    }
    state.color = *color;
    ui.data_mut(|data| data.insert_temp(id, state));
}

/// The top row: the number format, a copy button, and the red, green and blue values.
fn channel_values(ui: &mut Ui, color: &mut Color32) {
    let theme = Theme::of(ui.ctx());
    let format = ui.visuals().numeric_color_space;
    ui.allocate_ui_with_layout(
        vec2(WIDTH, VALUE_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            let (letter, hint, other) = match format {
                NumericColorSpace::GammaByte => {
                    ("U8", "Show values from 0 to 1", NumericColorSpace::Linear)
                }
                NumericColorSpace::Linear => (
                    "F",
                    "Show values from 0 to 255",
                    NumericColorSpace::GammaByte,
                ),
            };
            if tile_button(ui, 28.0, Glyph::Letter(letter), hint).clicked() {
                ui.ctx()
                    .all_styles_mut(|style| style.visuals.numeric_color_space = other);
            }
            let copy = tile_button(ui, 24.0, Glyph::Icon(Icon::Tag, 12.0), "Copy color values");

            let style = ui.style_mut();
            style
                .text_styles
                .insert(TextStyle::Button, FontId::proportional(text_size::MEDIUM));
            style.drag_value_text_style = TextStyle::Button;
            style.spacing.button_padding = Vec2::ZERO;
            for widget in [
                &mut style.visuals.widgets.inactive,
                &mut style.visuals.widgets.hovered,
                &mut style.visuals.widgets.active,
            ] {
                widget.weak_bg_fill = theme.panel;
            }
            let size = vec2((ui.available_width() - 2.0 * VALUE_GAP) / 3.0, VALUE_HEIGHT);
            ui.spacing_mut().interact_size = size;

            let channels = [("R  ", "Red"), ("G  ", "Green"), ("B  ", "Blue")];
            let values = match format {
                NumericColorSpace::GammaByte => {
                    let mut rgb = [color.r(), color.g(), color.b()];
                    let mut changed = false;
                    for (value, (prefix, label)) in rgb.iter_mut().zip(channels) {
                        let field = DragValue::new(value).speed(0.5).prefix(prefix);
                        changed |= ui.add_sized(size, field).on_hover_text(label).changed();
                    }
                    if changed {
                        *color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                    }
                    rgb.map(|value| value.to_string())
                }
                NumericColorSpace::Linear => {
                    let rgba = Rgba::from(*color);
                    let mut rgb = [rgba.r(), rgba.g(), rgba.b()];
                    let mut changed = false;
                    for (value, (prefix, label)) in rgb.iter_mut().zip(channels) {
                        let field = DragValue::new(value)
                            .speed(0.003)
                            .range(0.0..=1.0)
                            .fixed_decimals(2)
                            .prefix(prefix.trim_end().to_owned() + " ");
                        changed |= ui.add_sized(size, field).on_hover_text(label).changed();
                    }
                    if changed {
                        *color = Rgba::from_rgb(rgb[0], rgb[1], rgb[2]).into();
                    }
                    rgb.map(|value| format!("{value:.3}"))
                }
            };
            if copy.clicked() {
                ui.ctx().copy_text(values.join(", "));
            }
        },
    );
}

fn tile_button(ui: &mut Ui, width: f32, glyph: Glyph, label: &str) -> Response {
    let theme = Theme::of(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, VALUE_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    ui.painter()
        .rect_filled(rect, RADIUS, theme.interactive(theme.panel, &response));
    glyph.paint(ui, rect, theme.ink);
    response.on_hover_text(label)
}

/// A field for a hex code, of six digits or three (`F80`). It applies while typing,
/// because the layer may be deselected by the click that leaves the field. While the
/// code is incomplete, the last complete one stays.
fn hex_field(ui: &mut Ui, id: Id, draft: &mut Option<(String, Color32)>, color: &mut Color32) {
    let theme = Theme::of(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(WIDTH, 28.0), Sense::hover());
    ui.painter().rect(
        rect,
        RADIUS,
        theme.panel,
        Stroke::new(BORDER, theme.ink),
        StrokeKind::Inside,
    );
    let font = FontId::proportional(text_size::BIG);
    // Lovelo has no `#`, so paint the built-in font's thin one twice to make it bolder.
    for offset in [0.0, 0.8] {
        ui.painter().text(
            pos2(rect.left() + 12.0 + offset, rect.center().y),
            Align2::LEFT_CENTER,
            "#",
            font.clone(),
            theme.ink,
        );
    }

    let (mut text, last) = draft.clone().unwrap_or_else(|| {
        let digits = format!("{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
        (digits, *color)
    });
    let field = Rect::from_min_max(
        pos2(rect.left() + 29.0, rect.top() + 3.0),
        rect.max - vec2(10.0, 3.0),
    );
    // In a child, so that the smaller field doesn't move the next row up.
    let mut child = ui.new_child(UiBuilder::new().max_rect(field));
    let response = child.put(
        field,
        TextEdit::singleline(&mut text)
            .id(id)
            .font(font)
            .align(Align2::LEFT_CENTER)
            .frame(Frame::NONE),
    );
    response.widget_info(|| WidgetInfo::labeled(Role::TextInput, ui.is_enabled(), "Hex code"));

    if response.changed() {
        // A pasted code replaces the old one, wherever the cursor is.
        let pasted = ui.input(|input| {
            input.events.iter().find_map(|event| match event {
                Event::Paste(pasted) => {
                    let code = pasted.trim().trim_start_matches('#');
                    parse_hex(code).map(|_| code.to_owned())
                }
                _ => None,
            })
        });
        let digits = pasted.unwrap_or(text).to_uppercase();
        let digits = digits.chars().filter(char::is_ascii_hexdigit).take(6);
        let digits: String = digits.collect();
        *color = parse_hex(&digits).unwrap_or(last);
        // Three digits may be the start of six, so they don't count as the last code yet.
        let last = if digits.len() == 6 { *color } else { last };
        *draft = Some((digits, last));
    }
    if !response.has_focus() {
        *draft = None;
    }
}

/// Reads `RRGGBB`, or the short form `RGB`.
fn parse_hex(digits: &str) -> Option<Color32> {
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    let [_, r, g, b] = match digits.len() {
        3 => [0, value >> 8, value >> 4 & 0xF, value & 0xF].map(|digit| digit as u8 * 0x11),
        6 => value.to_be_bytes(),
        _ => return None,
    };
    Some(Color32::from_rgb(r, g, b))
}

fn saturation_brightness(ui: &mut Ui, theme: Theme, hsv: &mut Hsv) {
    let (rect, response) = ui.allocate_exact_size(vec2(WIDTH, 140.0), Sense::click_and_drag());
    response.widget_info(|| {
        WidgetInfo::labeled(Role::Slider, ui.is_enabled(), "Saturation and brightness")
    });
    if let Some(pointer) = response.interact_pointer_pos() {
        hsv.s = remap_clamp(pointer.x, rect.x_range(), 0.0..=1.0);
        hsv.v = remap_clamp(pointer.y, rect.bottom()..=rect.top(), 0.0..=1.0);
    }

    // Stretching the four corner colors gives exactly the colors in between.
    let full = Hsv {
        h: hsv.h,
        s: 1.0,
        v: 1.0,
    };
    let corners = vec![
        Color32::WHITE,
        full.to_color(),
        Color32::BLACK,
        Color32::BLACK,
    ];
    paint_gradient(ui, response.id, rect, ColorImage::new([2, 2], corners));

    let center = pos2(
        lerp(rect.x_range(), hsv.s),
        lerp(rect.bottom()..=rect.top(), hsv.v),
    );
    let painter = ui.painter().with_clip_rect(rect);
    painter.circle(
        center,
        7.0,
        hsv.to_color(),
        Stroke::new(BORDER, theme.handle),
    );
}

fn hue(ui: &mut Ui, theme: Theme, hue: &mut f32) {
    let (rect, response) = ui.allocate_exact_size(vec2(WIDTH, 16.0), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::slider(ui.is_enabled(), f64::from(*hue) * 360.0, "Hue"));
    if let Some(pointer) = response.interact_pointer_pos() {
        *hue = remap_clamp(pointer.x, rect.x_range(), 0.0..=1.0);
    }

    let stops = (0..=6).map(|sector| {
        let h = sector as f32 / 6.0;
        Hsv { h, s: 1.0, v: 1.0 }.to_color()
    });
    let image = ColorImage::new([7, 1], stops.collect());
    paint_gradient(ui, response.id, rect, image);

    let center = pos2(lerp(rect.x_range(), *hue), rect.center().y);
    ui.painter().rect(
        Rect::from_center_size(center, vec2(9.0, 20.0)),
        RADIUS,
        theme.surface,
        Stroke::new(BORDER, theme.ink),
        StrokeKind::Inside,
    );
}

/// Stretches `image` over `rect`, so that its outer pixels end up on the edges.
fn paint_gradient(ui: &Ui, id: Id, rect: Rect, image: ColorImage) {
    let inset = vec2(0.5 / image.width() as f32, 0.5 / image.height() as f32);
    let uv = Rect::from_min_max(inset.to_pos2(), pos2(1.0 - inset.x, 1.0 - inset.y));
    let texture = ui.ctx().load_texture_cached(
        "color-picker",
        id.with("gradient"),
        image,
        TextureOptions::LINEAR,
    );
    ui.painter()
        .add(RectShape::filled(rect, RADIUS, Color32::WHITE).with_texture(texture.id(), uv));
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Hsv = Hsv {
        h: 0.0,
        s: 1.0,
        v: 1.0,
    };

    #[test]
    fn colors_survive_the_trip_through_hsv() {
        for r in (0..=255).step_by(15) {
            for g in (0..=255).step_by(15) {
                for b in (0..=255).step_by(15) {
                    let color = Color32::from_rgb(r, g, b);
                    assert_eq!(Hsv::from_color(color, RED).to_color(), color);
                }
            }
        }
    }

    #[test]
    fn grays_keep_the_previous_hue() {
        let blue = Hsv { h: 0.6, ..RED };
        assert_eq!(Hsv::from_color(Color32::GRAY, blue).h, 0.6);
        let black = Hsv::from_color(Color32::BLACK, blue);
        assert_eq!((black.h, black.s, black.v), (0.6, 1.0, 0.0));
    }

    #[test]
    fn hex_codes_are_read() {
        assert_eq!(
            parse_hex("3f3857"),
            Some(Color32::from_rgb(0x3F, 0x38, 0x57))
        );
        assert_eq!(parse_hex("F80"), Some(Color32::from_rgb(0xFF, 0x88, 0)));
        for bad in ["", "12", "1234", "+12345", "GGGGGG", "éé"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
    }
}
