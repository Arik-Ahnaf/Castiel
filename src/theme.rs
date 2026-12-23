//! Color themes, loaded from the JSON files in `themes/`.
//!
//! `palette.json` holds the design's palette. Each theme file maps the roles
//! below to either a `collection.color` from that palette or a `#RRGGBB` value.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use eframe::egui::{self, Color32, Context, Id, Shadow, Stroke, Visuals};
use serde::{Deserialize, Serialize};

type Palette = BTreeMap<String, BTreeMap<String, String>>;

static PALETTE: LazyLock<Palette> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../themes/palette.json")).expect("palette.json is valid")
});
static PASTEL: LazyLock<Theme> = LazyLock::new(|| load(include_str!("../themes/pastel.json")));
static DARK: LazyLock<Theme> = LazyLock::new(|| load(include_str!("../themes/dark.json")));

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    #[default]
    Pastel,
    Dark,
}

impl ThemeChoice {
    pub fn theme(self) -> Theme {
        match self {
            Self::Pastel => *PASTEL,
            Self::Dark => *DARK,
        }
    }
}

/// What each color is used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub dark: bool,
    /// Window background.
    pub window: Color32,
    /// Controls that sit on a toolbar, and popups.
    pub surface: Color32,
    /// The preview area, fields and the settings sidebar.
    pub panel: Color32,
    /// The docked editor panels.
    pub toolbar: Color32,
    /// Buttons and selected states.
    pub accent: Color32,
    /// Destructive actions.
    pub danger: Color32,
    /// Text, icons and borders.
    pub ink: Color32,
    /// Selection box, drawn over the user's image.
    pub selection: Color32,
    /// Fill of the selection handles.
    pub handle: Color32,
    /// The grip that resizes the window.
    pub grip: Color32,
}

#[derive(Deserialize)]
struct ThemeFile {
    dark: bool,
    window: String,
    surface: String,
    panel: String,
    toolbar: String,
    accent: String,
    danger: String,
    ink: String,
    selection: String,
    handle: String,
    grip: String,
}

fn load(json: &str) -> Theme {
    let file: ThemeFile = serde_json::from_str(json).expect("theme file is valid");
    Theme {
        dark: file.dark,
        window: resolve(&file.window),
        surface: resolve(&file.surface),
        panel: resolve(&file.panel),
        toolbar: resolve(&file.toolbar),
        accent: resolve(&file.accent),
        danger: resolve(&file.danger),
        ink: resolve(&file.ink),
        selection: resolve(&file.selection),
        handle: resolve(&file.handle),
        grip: resolve(&file.grip),
    }
}

fn resolve(value: &str) -> Color32 {
    let hex = match value.split_once('.') {
        Some((collection, name)) => PALETTE
            .get(collection)
            .and_then(|colors| colors.get(name))
            .unwrap_or_else(|| panic!("palette.json has no color {value}")),
        None => value,
    };
    Color32::from_hex(hex).unwrap_or_else(|_| panic!("{hex} is not a color"))
}

impl Theme {
    /// The theme set by the last [`Theme::apply`].
    pub fn of(ctx: &Context) -> Self {
        ctx.data(|data| data.get_temp(Id::NULL))
            .unwrap_or_else(|| ThemeChoice::default().theme())
    }

    /// Makes this the current theme, and styles egui's own widgets to match.
    pub fn apply(self, ctx: &Context) {
        ctx.data_mut(|data| data.insert_temp(Id::NULL, self));

        let base = if self.dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        ctx.set_theme(base);

        let mut visuals = if self.dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        visuals.override_text_color = Some(self.ink);
        visuals.panel_fill = self.window;
        visuals.window_fill = self.surface;
        visuals.window_stroke = Stroke::NONE;
        visuals.window_shadow = shadow([0, 4]);
        visuals.popup_shadow = shadow([0, 4]);
        visuals.window_corner_radius = 4.into();
        visuals.menu_corner_radius = 4.into();
        visuals.extreme_bg_color = self.panel;
        visuals.selection.bg_fill = self.accent;
        visuals.selection.stroke = Stroke::new(1.0, self.ink);
        visuals.text_cursor.stroke.color = self.ink;
        for widget in [
            &mut visuals.widgets.noninteractive,
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
        ] {
            widget.bg_fill = self.accent;
            widget.weak_bg_fill = self.accent;
            widget.bg_stroke = Stroke::NONE;
            widget.fg_stroke.color = self.ink;
            widget.corner_radius = 4.into();
            widget.expansion = 0.0;
        }
        // Set for both, so that the system's light or dark preference can't change the look.
        ctx.set_visuals_of(egui::Theme::Light, visuals.clone());
        ctx.set_visuals_of(egui::Theme::Dark, visuals);
    }

    /// Covers the window behind a dialog: the ink at 45%.
    pub fn overlay(self) -> Color32 {
        let ink = if self.dark { Color32::BLACK } else { self.ink };
        ink.gamma_multiply(0.45)
    }

    /// `color`, shifted slightly toward the ink while hovered or pressed.
    pub fn interactive(self, color: Color32, response: &egui::Response) -> Color32 {
        let amount = if response.is_pointer_button_down_on() {
            0.16
        } else if response.hovered() || response.has_focus() {
            0.08
        } else {
            0.0
        };
        color.lerp_to_gamma(self.ink, amount)
    }
}

/// The design's drop shadow: 25% black, 4 px blur.
pub fn shadow(offset: [i8; 2]) -> Shadow {
    Shadow {
        offset,
        blur: 4,
        spread: 0,
        color: Color32::from_black_alpha(64),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pastel_theme_uses_the_design_palette() {
        let theme = ThemeChoice::Pastel.theme();
        assert_eq!(theme.accent, Color32::from_rgb(0xCD, 0xC5, 0xF7));
        assert_eq!(theme.panel, Color32::from_rgb(0xD3, 0xEF, 0xE0));
        assert_eq!(theme.toolbar, Color32::from_rgb(0xFF, 0xB8, 0xBF));
        assert_eq!(theme.window, Color32::from_rgb(0xFF, 0xF9, 0xEE));
        assert_eq!(theme.ink, Color32::from_rgb(0x3F, 0x38, 0x57));
    }

    #[test]
    fn dark_theme_loads() {
        assert!(ThemeChoice::Dark.theme().dark);
    }

    #[test]
    fn every_palette_entry_is_a_color() {
        for (collection, colors) in PALETTE.iter() {
            for name in colors.keys() {
                resolve(&format!("{collection}.{name}"));
            }
        }
    }
}
