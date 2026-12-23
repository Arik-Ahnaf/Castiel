//! Builds the Lovelo font into the app if its file is in `assets/fonts`. The font can't be
//! in the repository, see `PACKAGING.md`.

use std::path::{Path, PathBuf};

const FOLDER: &str = "assets/fonts";

fn main() {
    println!("cargo::rerun-if-changed={FOLDER}");
    println!("cargo::rustc-check-cfg=cfg(bundled_lovelo)");
    if let Some(font) = find_font(Path::new(FOLDER)) {
        let output = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("lovelo");
        std::fs::copy(font, output).unwrap();
        println!("cargo::rustc-cfg=bundled_lovelo");
    }
}

fn find_font(folder: &Path) -> Option<PathBuf> {
    let files = std::fs::read_dir(folder).ok()?.flatten();
    files.map(|file| file.path()).find(|path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = name.to_lowercase();
        let is_font = name.ends_with(".ttf") || name.ends_with(".otf");
        // The two line styles are too thin for captions.
        is_font && name.starts_with("lovelo") && !name.contains("line")
    })
}
