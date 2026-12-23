//! Font setup.
//!
//! Lovelo can't be in the repository, because its license may not allow redistributing it.
//! If its file is in `assets/fonts` when the app is built, it is built into the app.
//! Otherwise it is looked up in the system font folders at startup, and when it is
//! missing there too, egui's built-in font is used instead.

#[cfg(not(bundled_lovelo))]
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{Context, FontData, FontDefinitions, FontFamily, FontId, FontTweak};

const LOVELO: &str = "Lovelo";
const BUILT_IN: &str = "Built-in";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FontChoice {
    #[default]
    Lovelo,
    BuiltIn,
}

impl FontChoice {
    pub const ALL: [(Self, &str); 2] = [(Self::Lovelo, LOVELO), (Self::BuiltIn, BUILT_IN)];

    pub fn id(self, size: f32) -> FontId {
        let name = match self {
            Self::Lovelo => LOVELO,
            Self::BuiltIn => BUILT_IN,
        };
        FontId::new(size, FontFamily::Name(name.into()))
    }
}

/// Installs the fonts, with `ui_font` as the font of the interface.
pub fn install(ctx: &Context, ui_font: FontChoice) {
    let mut fonts = FontDefinitions::default();
    let built_in = fonts.families[&FontFamily::Proportional].clone();
    let mut lovelo = built_in.clone();

    if let Some(data) = load_lovelo() {
        let data = data.tweak(FontTweak {
            // Lovelo is all capitals, so center the capitals in the row.
            y_offset_factor: 0.107,
            ..Default::default()
        });
        fonts.font_data.insert(LOVELO.to_owned(), Arc::new(data));
        lovelo.insert(0, LOVELO.to_owned());
    }

    let ui_family = match ui_font {
        FontChoice::Lovelo => lovelo.clone(),
        FontChoice::BuiltIn => built_in.clone(),
    };
    fonts.families.insert(FontFamily::Proportional, ui_family);
    fonts
        .families
        .insert(FontFamily::Name(LOVELO.into()), lovelo);
    fonts
        .families
        .insert(FontFamily::Name(BUILT_IN.into()), built_in);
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
