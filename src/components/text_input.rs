use eframe::egui::{
    Align2, FontId, Frame, Response, Sense, Stroke, StrokeKind, TextEdit, Ui, vec2,
};

use super::{BORDER, RADIUS, text_size};
use crate::theme::Theme;

/// A one-line field for keys and passwords. What is typed is shown as dots.
pub fn secret_input(ui: &mut Ui, text: &mut String, hint: &str) -> Response {
    let theme = Theme::of(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(150.0, 26.0), Sense::hover());
    ui.painter().rect(
        rect,
        RADIUS,
        theme.panel,
        Stroke::new(BORDER, theme.ink),
        StrokeKind::Inside,
    );
    ui.put(
        rect.shrink2(vec2(9.0, 3.0)),
        TextEdit::singleline(text)
            .password(true)
            .hint_text(hint)
            .font(FontId::proportional(text_size::MEDIUM))
            .align(Align2::LEFT_CENTER)
            .frame(Frame::NONE),
    )
}
