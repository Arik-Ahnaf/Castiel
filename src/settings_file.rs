//! The JSON file that the settings are saved in.
//!
//! It is beside the program. When the app was built from source, that is the project folder
//! instead of the one inside `target`. Folders that the app can't write to, or that it shares
//! with other programs, can't have it, so there it is in the user's config folder. That is
//! the case for the Arch package and the AppImage.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use crate::settings::Settings;

const NAME: &str = "castiel-settings.json";

/// Where the settings are saved. This never changes while the app runs.
pub struct SettingsFile(PathBuf);

impl SettingsFile {
    /// `None` if there is no folder for it.
    pub fn find() -> Option<Self> {
        let program = std::env::current_exe().ok();
        let beside = program.as_deref().and_then(root_folder);
        let folder = beside
            .filter(|folder| can_write(folder))
            .map(Path::to_owned)
            .or_else(|| Some(dirs::config_dir()?.join("castiel")))?;
        Some(Self::in_folder(&folder))
    }

    pub fn in_folder(folder: &Path) -> Self {
        Self(folder.join(NAME))
    }

    /// The defaults if nothing was saved yet. Fails if the file can't be used.
    pub fn load(&self) -> io::Result<Settings> {
        match fs::read_to_string(&self.0) {
            Ok(text) => Ok(serde_json::from_str(&text)?),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Settings::default()),
            Err(error) => Err(error),
        }
    }

    /// Replaces the file in one step, so that a failure leaves the old one.
    pub fn save(&self, settings: &Settings) -> io::Result<()> {
        let folder = self.0.parent().expect("the file is in a folder");
        fs::create_dir_all(folder)?;
        let mut text = serde_json::to_string_pretty(settings)?;
        text.push('\n');
        let new = new_file(folder);
        let result = fs::write(&new, text).and_then(|()| fs::rename(&new, &self.0));
        if result.is_err() {
            let _ = fs::remove_file(&new);
        }
        result
    }
}

/// The app's own folder, or `None` if the program is in one that is shared, such as `/usr/bin`.
fn root_folder(program: &Path) -> Option<&Path> {
    let folder = program.parent()?;
    // Cargo puts the program in `target/debug` or `target/release`.
    let project = folder
        .parent()
        .filter(|target| target.ends_with("target"))
        .and_then(Path::parent)
        .filter(|project| project.join("Cargo.toml").is_file());
    project.or_else(|| (!folder.ends_with("bin")).then_some(folder))
}

/// The settings are written to this file first.
fn new_file(folder: &Path) -> PathBuf {
    folder.join(format!("{NAME}.new"))
}

/// Tries it, because permissions alone don't tell on every system.
fn can_write(folder: &Path) -> bool {
    let file = new_file(folder);
    let written = fs::write(&file, "").is_ok();
    let _ = fs::remove_file(&file);
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ExportFormat;
    use crate::theme::ThemeChoice;

    /// An empty folder for one test.
    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("castiel-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn settings_survive_a_restart() {
        let folder = folder("settings");
        // The folder in the config folder may not exist yet.
        let file = SettingsFile::in_folder(&folder.join("castiel"));
        assert!(file.load().unwrap() == Settings::default());

        let mut settings = Settings {
            theme: ThemeChoice::Dark,
            export_format: ExportFormat::Webp,
            auto_update: false,
            skipped_update: Some(semver::Version::new(1, 1, 0)),
            ..Settings::default()
        };
        settings.shortcuts.enabled = true;
        file.save(&Settings::default()).unwrap();
        file.save(&settings).unwrap();
        assert!(file.load().unwrap() == settings);
        assert_eq!(fs::read_dir(folder.join("castiel")).unwrap().count(), 1);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn missing_settings_are_the_defaults_and_bad_files_fail() {
        let folder = folder("bad-settings");
        let file = SettingsFile::in_folder(&folder);
        fs::write(&file.0, r#"{"theme": "dark"}"#).unwrap();
        let expected = Settings {
            theme: ThemeChoice::Dark,
            ..Settings::default()
        };
        assert!(file.load().unwrap() == expected);
        for text in ["", "{", r#"{"theme": "blue"}"#] {
            fs::write(&file.0, text).unwrap();
            assert!(file.load().is_err());
        }
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_file_is_in_the_apps_own_folder() {
        let project = folder("project");
        let built = project.join("target").join("debug").join("castiel");
        // Without a project, that is a folder like any other.
        assert_eq!(root_folder(&built), built.parent());
        fs::write(project.join("Cargo.toml"), "").unwrap();
        assert_eq!(root_folder(&built), Some(project.as_path()));
        assert_eq!(root_folder(&project.join("castiel")), Some(&*project));
        assert_eq!(root_folder(Path::new("/usr/bin/castiel")), None);

        assert!(can_write(&project));
        assert!(!can_write(&project.join("missing")));
        assert_eq!(fs::read_dir(&project).unwrap().count(), 1);
        fs::remove_dir_all(&project).unwrap();
    }
}
