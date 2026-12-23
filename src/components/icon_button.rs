use eframe::egui::{
    Align2, Color32, CornerRadius, FontId, Rect, Response, Role, Sense, Ui, Vec2, Widget,
    WidgetInfo,
};

use super::{RADIUS, text_size};
use crate::icons::Icon;
use crate::theme::Theme;

/// What an [`IconButton`] or field shows: an icon, or a letter where the design uses one.
#[derive(Clone, Copy)]
pub enum Glyph {
    Icon(Icon, f32),
    Letter(&'static str),
}

impl Glyph {
    /// Paints the glyph centered in `rect`.
    pub fn paint(self, ui: &Ui, rect: Rect, color: Color32) {
        match self {
            Self::Icon(icon, size) => icon.paint(
                ui,
                Rect::from_center_size(rect.center(), Vec2::splat(size)),
                color,
            ),
            Self::Letter(letter) => {
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    letter,
                    FontId::proportional(text_size::MEDIUM),
                    color,
                );
            }
        }
    }
}

/// A button with an icon. `label` is its tooltip and accessible name.
pub struct IconButton<'a> {
    glyph: Glyph,
    label: &'a str,
    size: Vec2,
    corners: CornerRadius,
    selected: bool,
    fill: Option<Color32>,
}

impl<'a> IconButton<'a> {
    /// A 24 px toolbar button.
    pub fn new(icon: Icon, label: &'a str) -> Self {
        Self::with_glyph(Glyph::Icon(icon, 14.0), label)
    }

    pub fn with_glyph(glyph: Glyph, label: &'a str) -> Self {
        Self {
            glyph,
            label,
            size: Vec2::splat(24.0),
            corners: RADIUS.into(),
            selected: false,
            fill: None,
        }
    }

    /// Without a background until it is hovered or selected.
    pub fn bare(mut self) -> Self {
        self.fill = Some(Color32::TRANSPARENT);
        self
    }

    /// With another background than the toolbar's buttons.
    pub fn fill(mut self, fill: Color32) -> Self {
        self.fill = Some(fill);
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = Vec2::splat(size);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.size.x = width;
        self
    }

    pub fn corners(mut self, corners: CornerRadius) -> Self {
        self.corners = corners;
        self
    }

    pub fn icon_size(mut self, icon_size: f32) -> Self {
        if let Glyph::Icon(_, size) = &mut self.glyph {
            *size = icon_size;
        }
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

impl Widget for IconButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = Theme::of(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(self.size, Sense::click());
        response.widget_info(|| {
            WidgetInfo::selected(Role::Button, ui.is_enabled(), self.selected, self.label)
        });
        let fill = if self.selected {
            theme.accent
        } else {
            self.fill.unwrap_or(theme.surface)
        };
        ui.painter()
            .rect_filled(rect, self.corners, theme.interactive(fill, &response));
        self.glyph.paint(ui, rect, theme.ink);
        response.on_hover_text(self.label)
    }
}
