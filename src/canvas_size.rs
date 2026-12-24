//! The dialog that changes the size of the canvas.

use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::{
    Align2, Context, FontId, Frame, Id, Key, Modal, Pos2, Rect, Response, Role, Sense, Stroke,
    StrokeKind, TextEdit, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use crate::components::{BORDER, Button, IconButton, RADIUS, text_size};
use crate::editor::check_size;
use crate::icons::Icon;
use crate::theme::{Theme, shadow};

const SIZE: Vec2 = vec2(260.0, 167.0);
const FIELD: Vec2 = vec2(91.0, 30.0);
/// Enough for the largest side an image can have.
const MAX_DIGITS: usize = 5;

/// What the user did with the dialog.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    Cancel,
    Set(Vec2),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Width,
    Height,
}

pub struct CanvasSizeDialog {
    size: LinkedSize,
    /// Whether the width has to get the focus, so that it can be typed right away.
    focus: bool,
}

/// The two numbers as they are typed.
struct LinkedSize {
    width: String,
    height: String,
    /// Whether changing one side changes the other one to keep the proportions.
    linked: bool,
    /// The size whose proportions are kept. Rounded numbers would drift away from them.
    reference: Vec2,
}

impl LinkedSize {
    fn new(size: Vec2) -> Self {
        let size = size.round().max(Vec2::splat(1.0));
        Self {
            width: size.x.to_string(),
            height: size.y.to_string(),
            linked: true,
            reference: size,
        }
    }

    /// `None` while a side is empty or zero.
    fn typed(&self) -> Option<[usize; 2]> {
        let side = |text: &str| text.parse().ok().filter(|side| *side > 0);
        Some([side(&self.width)?, side(&self.height)?])
    }

    /// The new size, or why it can't be used.
    fn checked(&self) -> Result<Vec2, &'static str> {
        let [width, height] = self.typed().ok_or("Enter a width and a height")?;
        check_size(width, height).map_err(|_| "This size is too large")?;
        Ok(vec2(width as f32, height as f32))
    }

    fn set_linked(&mut self, linked: bool) {
        self.linked = linked;
        if let Some([width, height]) = self.typed().filter(|_| linked) {
            self.reference = vec2(width as f32, height as f32);
        }
    }

    /// Cleans up what was typed in a side, and changes the other one if they are linked.
    fn edited(&mut self, side: Side) {
        let ratio = self.reference.y / self.reference.x;
        let (text, other, scale) = match side {
            Side::Width => (&mut self.width, &mut self.height, ratio),
            Side::Height => (&mut self.height, &mut self.width, 1.0 / ratio),
        };
        text.retain(|character| character.is_ascii_digit());
        text.truncate(MAX_DIGITS);
        if !self.linked {
            return;
        }
        // While a side is empty, the other one stays.
        if let Ok(value) = text.parse::<u32>()
            && value > 0
        {
            *other = (value as f32 * scale).round().max(1.0).to_string();
        }
    }
}

impl CanvasSizeDialog {
    /// Starts with the current size of the canvas.
    pub fn new(size: Vec2) -> Self {
        Self {
            size: LinkedSize::new(size),
            focus: true,
        }
    }

    pub fn show(&mut self, ctx: &Context) -> Option<Choice> {
        let theme = Theme::of(ctx);
        let response = Modal::new(Id::unique("canvas-size"))
            .backdrop_color(theme.overlay())
            .frame(Frame::new())
            .show(ctx, |ui| self.content(ui, theme));
        // As in the update dialog, a click beside the dialog doesn't close it.
        if !response.backdrop_response.clicked() && response.should_close() {
            return Some(Choice::Cancel);
        }
        response.inner
    }

    fn content(&mut self, ui: &mut Ui, theme: Theme) -> Option<Choice> {
        let (rect, response) = ui.allocate_exact_size(SIZE, Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, "Change the canvas size"));
        ui.painter().add(shadow([0, 4]).as_shape(rect, RADIUS));
        ui.painter().rect_filled(rect, RADIUS, theme.surface);

        let title = pos2(rect.center().x, rect.top() + 25.7);
        ui.painter().text(
            title,
            Align2::CENTER_CENTER,
            "Canvas size",
            FontId::proportional(text_size::BIG),
            theme.ink,
        );
        let line = Rect::from_min_size(rect.min + vec2(65.0, 37.4), vec2(130.0, 2.0));
        ui.painter().rect_filled(line, 0, theme.accent);

        self.field(ui, theme, rect.min + vec2(20.0, 55.4), Side::Width);
        let link = self.link_button(ui, rect.min + vec2(117.0, 71.0));
        self.field(ui, theme, rect.min + vec2(149.0, 55.4), Side::Height);

        let new_size = self.size.checked();
        let button = vec2(105.0, Button::SIZE.y);
        let cancel_rect = Rect::from_min_size(rect.min + vec2(20.0, 117.0), button);
        let set_rect = cancel_rect.translate(vec2(button.x + 10.0, 0.0));
        let cancel = ui.put(
            cancel_rect,
            Button::new("Cancel").width(button.x).outlined(),
        );
        let set = ui
            .add_enabled_ui(new_size.is_ok(), |ui| {
                ui.put(set_rect, Button::new("Set").width(button.x))
            })
            .inner;
        // Enter presses the button that has the focus, and otherwise sets the size.
        let on_button = [&cancel, &set, &link].iter().any(|it| it.has_focus());
        let enter = !on_button && ui.input(|input| input.key_pressed(Key::Enter));
        if cancel.clicked() {
            return Some(Choice::Cancel);
        }
        match new_size {
            Ok(size) if set.clicked() || enter => Some(Choice::Set(size)),
            Ok(_) => None,
            Err(reason) => {
                set.on_disabled_hover_text(reason);
                None
            }
        }
    }
    /// A label with a number field below it.
    fn field(&mut self, ui: &mut Ui, theme: Theme, corner: Pos2, side: Side) {
        let (label, text) = match side {
            Side::Width => ("Width", &mut self.size.width),
            Side::Height => ("Height", &mut self.size.height),
        };
        let medium = FontId::proportional(text_size::MEDIUM);
        ui.painter().text(
            corner + vec2(0.0, 4.3),
            Align2::LEFT_CENTER,
            label,
            medium.clone(),
            theme.ink,
        );
        let rect = Rect::from_min_size(corner + vec2(0.0, 15.6), FIELD);
        ui.painter().rect(
            rect,
            RADIUS,
            theme.panel,
            Stroke::new(BORDER, theme.ink),
            StrokeKind::Inside,
        );
        ui.painter().text(
            pos2(rect.left() + 64.0, rect.center().y),
            Align2::LEFT_CENTER,
            "px",
            medium,
            theme.ink.gamma_multiply(0.6),
        );

        let id = Id::unique(("canvas-size", label));
        let input = Rect::from_min_max(
            pos2(rect.left() + 12.0, rect.top() + 3.0),
            pos2(rect.left() + 62.0, rect.bottom() - 3.0),
        );
        let digits = text.chars().count();
        let mut child = ui.new_child(UiBuilder::new().max_rect(input));
        let mut output = child
            .scope_builder(UiBuilder::new().max_rect(input), |ui| {
                TextEdit::singleline(text)
                    .id(id)
                    .font(FontId::proportional(text_size::BIG))
                    .align(Align2::LEFT_CENTER)
                    .desired_width(input.width())
                    .min_size(input.size())
                    .frame(Frame::NONE)
                    .show(ui)
            })
            .inner;
        let response = output.response.response.clone();
        response.widget_info(|| WidgetInfo::labeled(Role::TextInput, ui.is_enabled(), label));

        if side == Side::Width && std::mem::take(&mut self.focus) {
            response.request_focus();
        }
        // Like when it is reached with Tab, so that typing replaces the number.
        if response.gained_focus() && !response.is_pointer_button_down_on() {
            let all = CCursorRange::two(CCursor::new(0), CCursor::new(digits));
            output.state.cursor.set_char_range(Some(all));
            output.state.store(ui.ctx(), id);
        }
        if response.changed() {
            self.size.edited(side);
        }
    }

    fn link_button(&mut self, ui: &mut Ui, corner: Pos2) -> Response {
        let linked = self.size.linked;
        let icon = if linked { Icon::Link } else { Icon::LinkSlash };
        let button = IconButton::new(icon, "Keep proportions")
            .size(FIELD.y)
            .width(26.0)
            .icon_size(18.0)
            .bare()
            .selected(linked);
        let rect = Rect::from_min_size(corner, vec2(26.0, FIELD.y));
        let response = ui.put(rect, button);
        // egui may lay out a frame twice, and reports clicks both times.
        if response.clicked() && ui.ctx().current_pass_index() == 0 {
            self.size.set_linked(!linked);
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(size: &mut LinkedSize, side: Side, text: &str) {
        match side {
            Side::Width => size.width = text.to_owned(),
            Side::Height => size.height = text.to_owned(),
        }
        size.edited(side);
    }

    #[test]
    fn linked_sides_keep_the_proportions_while_typing() {
        let mut size = LinkedSize::new(vec2(1080.0, 1200.0));
        // Rounding the first digits doesn't change the result.
        for (typed, height) in [("", "1200"), ("5", "6"), ("54", "60"), ("540", "600")] {
            edit(&mut size, Side::Width, typed);
            assert_eq!(size.height, height);
        }
        edit(&mut size, Side::Height, "2400");
        assert_eq!(size.checked(), Ok(vec2(2160.0, 2400.0)));
    }

    #[test]
    fn linking_again_keeps_the_new_proportions() {
        let mut size = LinkedSize::new(vec2(100.0, 100.0));
        size.set_linked(false);
        edit(&mut size, Side::Width, "200");
        assert_eq!(size.checked(), Ok(vec2(200.0, 100.0)));
        size.set_linked(true);
        edit(&mut size, Side::Height, "300");
        assert_eq!(size.checked(), Ok(vec2(600.0, 300.0)));
    }

    #[test]
    fn only_sizes_that_can_be_exported_are_accepted() {
        let mut size = LinkedSize::new(vec2(100.0, 100.0));
        edit(&mut size, Side::Width, "-1 2a0.");
        assert_eq!(size.width, "120");
        for bad in ["", "0", "16000", "99999"] {
            edit(&mut size, Side::Width, bad);
            assert!(size.checked().is_err(), "{bad}");
        }
        // The other side of a very long canvas is never zero.
        let mut size = LinkedSize::new(vec2(5000.0, 2.0));
        edit(&mut size, Side::Width, "10");
        assert_eq!(size.checked(), Ok(vec2(10.0, 1.0)));
    }
}
