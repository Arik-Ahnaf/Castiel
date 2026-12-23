//! Installing a verified package, which depends on how the app was installed.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Install {
    /// By the Windows installer.
    Windows,
    /// As an AppImage, at this path.
    AppImage(PathBuf),
    /// As a pacman package.
    Pacman,
    /// Any other way, such as built from source. The app can't update itself then.
    Manual,
}

/// What the app has to do after an update was installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Restart {
    /// Only close. The installer waits for that, and starts the new version.
    ByInstaller,
    /// Start this program and close.
    Program(PathBuf),
}

impl Install {
    pub fn detect() -> Self {
        let Ok(program) = std::env::current_exe() else {
            return Self::Manual;
        };
        if cfg!(windows) {
            return if program.with_file_name("uninstall.exe").is_file() {
                Self::Windows
            } else {
                Self::Manual
            };
        }
        // Set by the AppImage itself. Programs started from another AppImage inherit it, so
        // check that this program is inside of it.
        let variable = |name| std::env::var_os(name).map(PathBuf::from);
        if let (Some(file), Some(mounted)) = (variable("APPIMAGE"), variable("APPDIR"))
            && program.starts_with(mounted)
        {
            return Self::AppImage(file);
        }
        let owner = Command::new("pacman")
            .arg("-Qqo")
            .arg(&program)
            .stderr(Stdio::null())
            .output();
        match owner {
            Ok(output) if output.stdout.trim_ascii() == b"castiel" => Self::Pacman,
            _ => Self::Manual,
        }
    }

    /// How the name of the release's file for this installation ends.
    pub fn package_suffix(&self) -> Option<&'static str> {
        match self {
            Self::Windows => Some("-windows-x64-setup.exe"),
            Self::AppImage(_) => Some("-x86_64.AppImage"),
            Self::Pacman => Some("-x86_64.pkg.tar.zst"),
            Self::Manual => None,
        }
    }

    /// Installs a package, which must be verified already. May ask for the password.
    pub fn apply(&self, name: &str, bytes: &[u8]) -> Result<Restart, String> {
        let failed = |error: io::Error| format!("Couldn't install the update: {error}");
        match self {
            Self::Windows => {
                let installer = save(name, bytes).map_err(failed)?;
                Command::new(installer)
                    .args(["/S", "/RELAUNCH"])
                    .spawn()
                    .map_err(failed)?;
                Ok(Restart::ByInstaller)
            }
            Self::AppImage(file) => {
                replace(file, bytes).map_err(failed)?;
                Ok(Restart::Program(file.clone()))
            }
            Self::Pacman => {
                // Afterwards, the path would be that of the deleted old program.
                let program = std::env::current_exe().map_err(failed)?;
                let package = save(name, bytes).map_err(failed)?;
                let status = Command::new("pkexec")
                    .args(["pacman", "-U", "--noconfirm"])
                    .arg(&package)
                    .status();
                let _ = std::fs::remove_file(&package);
                match status.map_err(failed)?.code() {
                    Some(0) => Ok(Restart::Program(program)),
                    // The password dialog was closed, or could not be shown.
                    Some(126 | 127) => Err("The update wasn't allowed.".to_owned()),
                    _ => Err("Pacman couldn't install the update.".to_owned()),
                }
            }
            Self::Manual => Err("This copy of Castiel can't update itself.".to_owned()),
        }
    }
}

fn folder() -> Option<PathBuf> {
    Some(dirs::cache_dir()?.join("castiel").join("updates"))
}

/// Removes the installer of the last update.
pub fn clean_up() {
    if let Some(folder) = folder() {
        let _ = std::fs::remove_dir_all(folder);
    }
}

fn save(name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    let folder = folder().ok_or(io::ErrorKind::NotFound)?;
    std::fs::create_dir_all(&folder)?;
    // The name comes from the release, so make sure that it can't point elsewhere.
    let name = Path::new(name)
        .file_name()
        .ok_or(io::ErrorKind::InvalidInput)?;
    let path = folder.join(name);
    std::fs::write(&path, bytes)?;
    Ok(path)
}

/// Replaces a program in one step, so that a failure leaves the old one.
fn replace(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let permissions = std::fs::metadata(file)?.permissions();
    let mut name = file.file_name().unwrap_or_default().to_owned();
    name.push(".new");
    let new = file.with_file_name(name);
    let result = std::fs::write(&new, bytes)
        .and_then(|()| std::fs::set_permissions(&new, permissions))
        .and_then(|()| std::fs::rename(&new, file));
    if result.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_appimage_replaces_itself() {
        let folder = std::env::temp_dir().join(format!("castiel-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("Castiel.AppImage");
        std::fs::write(&file, "old").unwrap();
        #[cfg(unix)]
        std::fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();

        let install = Install::AppImage(file.clone());
        let restart = install.apply("castiel-1.1.0-x86_64.AppImage", b"new");
        assert_eq!(restart, Ok(Restart::Program(file.clone())));
        assert_eq!(std::fs::read(&file).unwrap(), b"new");
        #[cfg(unix)]
        {
            let permissions = std::fs::metadata(&file).unwrap().permissions();
            let mode = std::os::unix::fs::PermissionsExt::mode(&permissions);
            assert_eq!(mode & 0o777, 0o755);
        }
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);

        std::fs::remove_dir_all(&folder).unwrap();
        assert!(install.apply("x", b"new").is_err());
    }
}
