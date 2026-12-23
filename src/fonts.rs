//! Font setup.
//!
//! Lovelo can't be in the repository, because its license may not allow redistributing it.
//! If its file is in `assets/fonts` when the app is built, it is built into the app.
//! Otherwise it is looked up in the system font folders at startup, and when it is
//! missing there too, egui's built-in font is used instead.
//!
//! The fonts in `assets/fonts/open` are always built in, so that every system has them.

#[cfg(not(bundled_lovelo))]
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{Context, FontData, FontDefinitions, FontFamily, FontId, FontTweak};
use serde::{Deserialize, Serialize};

const LOVELO: &str = "Lovelo";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FontChoice {
    #[default]
    Lovelo,
    Anton,
    Arimo,
    BebasNeue,
    ComicRelief,
    Cousine,
    Tinos,
    BuiltIn,
}

impl FontChoice {
    /// All fonts with their names, in the order of the menus.
    pub const ALL: [(Self, &str); 8] = [
        (Self::Lovelo, LOVELO),
        (Self::Anton, "Anton"),
        (Self::Arimo, "Arimo"),
        (Self::BebasNeue, "Bebas Neue"),
        (Self::ComicRelief, "Comic Relief"),
        (Self::Cousine, "Cousine"),
        (Self::Tinos, "Tinos"),
        (Self::BuiltIn, "Built-in"),
    ];

    pub fn id(self, size: f32) -> FontId {
        FontId::new(size, self.family())
    }

    fn family(self) -> FontFamily {
        let name = Self::ALL.iter().find(|(font, _)| *font == self);
        FontFamily::Name(name.map_or(LOVELO, |(_, name)| name).into())
    }

    /// The font's file, or `None` if only egui's built-in font is available.
    fn load(self) -> Option<FontData> {
        let bytes: &'static [u8] = match self {
            Self::Lovelo => {
                return load_lovelo().map(|data| {
                    data.tweak(FontTweak {
                        // Lovelo is all capitals, so center the capitals in the row.
                        y_offset_factor: 0.107,
                        ..Default::default()
                    })
                });
            }
            Self::Anton => include_bytes!("../assets/fonts/open/Anton-Regular.ttf"),
            Self::Arimo => include_bytes!("../assets/fonts/open/Arimo[wght].ttf"),
            Self::BebasNeue => include_bytes!("../assets/fonts/open/BebasNeue-Regular.ttf"),
            Self::ComicRelief => include_bytes!("../assets/fonts/open/ComicRelief-Regular.ttf"),
            Self::Cousine => include_bytes!("../assets/fonts/open/Cousine-Regular.ttf"),
            Self::Tinos => include_bytes!("../assets/fonts/open/Tinos-Regular.ttf"),
            Self::BuiltIn => return None,
        };
        Some(FontData::from_static(bytes))
    }
}

/// Installs the fonts, with `ui_font` as the font of the interface.
pub fn install(ctx: &Context, ui_font: FontChoice) {
    let mut fonts = FontDefinitions::default();
    let built_in = fonts.families[&FontFamily::Proportional].clone();
    for (font, name) in FontChoice::ALL {
        // The built-in fonts step in for missing letters.
        let mut family = built_in.clone();
        if let Some(data) = font.load() {
            fonts.font_data.insert(name.to_owned(), Arc::new(data));
            family.insert(0, name.to_owned());
        }
        if font == ui_font {
            fonts
                .families
                .insert(FontFamily::Proportional, family.clone());
        }
        fonts.families.insert(font.family(), family);
    }
    ctx.set_fonts(fonts);
}

#[cfg(bundled_lovelo)]
fn load_lovelo() -> Option<FontData> {
    let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/lovelo"));
    Some(FontData::from_static(bytes))
}

#[cfg(not(bundled_lovelo))]
fn load_lovelo() -> Option<FontData> {
    let bytes = std::fs::read(find_lovelo()?).ok()?;
    Some(FontData::from_owned(bytes))
}

#[cfg(not(bundled_lovelo))]
fn find_lovelo() -> Option<PathBuf> {
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let mut folders = Vec::new();
    if cfg!(windows) {
        folders.extend(env("LOCALAPPDATA").map(|dir| dir.join("Microsoft/Windows/Fonts")));
        folders.extend(env("WINDIR").map(|dir| dir.join("Fonts")));
    } else {
        folders.extend(env("XDG_DATA_HOME").map(|dir| dir.join("fonts")));
        if let Some(home) = env("HOME") {
            folders.push(home.join(".local/share/fonts"));
            folders.push(home.join(".fonts"));
        }
        folders.push("/usr/local/share/fonts".into());
        folders.push("/usr/share/fonts".into());
    }
    folders.iter().find_map(|folder| find_in(folder, 4))
}

/// Looks for a Lovelo font file in `folder`, at most `depth` folders down.
#[cfg(not(bundled_lovelo))]
fn find_in(folder: &Path, depth: usize) -> Option<PathBuf> {
    let mut subfolders = Vec::new();
    for entry in std::fs::read_dir(folder).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            subfolders.push(path);
        } else {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            let is_font = name.ends_with(".ttf") || name.ends_with(".otf");
            // Lovelo also comes in two line styles, which are too thin for captions.
            if is_font && name.starts_with("lovelo") && !name.contains("line") {
                return Some(path);
            }
        }
    }
    let depth = depth.checked_sub(1)?;
    subfolders.iter().find_map(|path| find_in(path, depth))
}
