//! The shortcut that opens the app from anywhere, and the file that remembers it.

use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use eframe::egui::{Event, Key, Modifiers};
use serde::{Deserialize, Serialize};

/// Keys that can be part of a shortcut, with their names in XKB and in the browsers' standard,
/// which Linux and Windows use for shortcuts. Letters, digits and F keys are not listed.
const KEYS: [(Key, &str, &str); 11] = [
    (Key::Space, "space", "Space"),
    (Key::ArrowLeft, "Left", "ArrowLeft"),
    (Key::ArrowRight, "Right", "ArrowRight"),
    (Key::ArrowUp, "Up", "ArrowUp"),
    (Key::ArrowDown, "Down", "ArrowDown"),
    (Key::Home, "Home", "Home"),
    (Key::End, "End", "End"),
    (Key::Insert, "Insert", "Insert"),
    (Key::Delete, "Delete", "Delete"),
    (Key::PageUp, "Prior", "PageUp"),
    (Key::PageDown, "Next", "PageDown"),
];

/// Ctrl or Alt, or both, with another key. Shortcuts without them would take keys that are
/// needed for typing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Shortcut {
    ctrl: bool,
    alt: bool,
    shift: bool,
    key: Key,
}

impl Default for Shortcut {
    fn default() -> Self {
        Self {
            ctrl: true,
            alt: true,
            shift: false,
            key: Key::M,
        }
    }
}

impl Shortcut {
    /// `None` if the keys can't be a shortcut.
    pub fn new(modifiers: Modifiers, key: Key) -> Option<Self> {
        let shortcut = Self {
            ctrl: modifiers.ctrl,
            alt: modifiers.alt,
            shift: modifiers.shift,
            key,
        };
        ((shortcut.ctrl || shortcut.alt) && shortcut.key_names().is_some()).then_some(shortcut)
    }

    /// The shortcut that is pressed in this event.
    pub fn pressed(event: &Event) -> Option<Self> {
        let Event::Key {
            key,
            physical_key,
            pressed: true,
            modifiers,
            ..
        } = event
        else {
            return None;
        };
        // With Shift, the key may be a symbol such as "!", and only the physical one a digit.
        Self::new(*modifiers, *key).or_else(|| Self::new(*modifiers, (*physical_key)?))
    }

    fn key_names(self) -> Option<(String, String)> {
        if let Some((_, xkb, code)) = KEYS.into_iter().find(|(key, ..)| *key == self.key) {
            return Some((xkb.to_owned(), code.to_owned()));
        }
        let name = self.key.name();
        match name.as_bytes() {
            [b'A'..=b'Z'] => Some((name.to_lowercase(), format!("Key{name}"))),
            [b'0'..=b'9'] => Some((name.to_owned(), format!("Digit{name}"))),
            [b'F', b'1'..=b'9'] | [b'F', b'1', b'0'..=b'2'] => {
                Some((name.to_owned(), name.to_owned()))
            }
            _ => None,
        }
    }

    fn join(self, separator: &str, key: &str) -> String {
        let modifiers = [
            (self.ctrl, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
        ];
        let modifiers = modifiers.into_iter().filter(|(on, _)| *on);
        let mut parts: Vec<_> = modifiers.map(|(_, name)| name).collect();
        parts.push(key);
        parts.join(separator)
    }

    /// In the format of the XDG shortcuts specification.
    pub fn xdg(self) -> String {
        let (key, _) = self.key_names().expect("it was checked");
        let modifiers = [
            (self.ctrl, "CTRL+"),
            (self.alt, "ALT+"),
            (self.shift, "SHIFT+"),
        ];
        let modifiers = modifiers.into_iter().filter(|(on, _)| *on);
        modifiers.map(|(_, name)| name).collect::<String>() + &key
    }

    /// In the format of the global-hotkey crate.
    pub fn hotkey(self) -> String {
        let (_, code) = self.key_names().expect("it was checked");
        self.join("+", &code)
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.join(" + ", self.key.name()))
    }
}

impl From<Shortcut> for String {
    fn from(shortcut: Shortcut) -> Self {
        shortcut.to_string()
    }
}

impl FromStr for Shortcut {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (modifiers, key) = text.rsplit_once('+').ok_or("a modifier is missing")?;
        let key = Key::from_name(key.trim()).ok_or("the key is unknown")?;
        let mut pressed = Modifiers::NONE;
        for modifier in modifiers.split('+') {
            match modifier.trim() {
                "Ctrl" => pressed.ctrl = true,
                "Alt" => pressed.alt = true,
                "Shift" => pressed.shift = true,
                _ => return Err("the modifier is unknown"),
            }
        }
        Self::new(pressed, key).ok_or("the keys can't be a shortcut")
    }
}

impl TryFrom<String> for Shortcut {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

/// The settings for shortcuts, as they are saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shortcuts {
    /// Off until the user turns it on, because a shortcut takes its keys from all apps.
    pub enabled: bool,
    pub open: Shortcut,
}

impl Shortcuts {
    fn file() -> Option<PathBuf> {
        Some(dirs::config_dir()?.join("castiel").join("shortcuts.json"))
    }

    /// Without a valid file, these are the defaults.
    pub fn load() -> Self {
        Self::file()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(self) -> std::io::Result<()> {
        let file = Self::file().ok_or(std::io::ErrorKind::NotFound)?;
        std::fs::create_dir_all(file.parent().expect("the file is in a folder"))?;
        let text = serde_json::to_string_pretty(&self).expect("they are plain data");
        std::fs::write(file, text)
    }

    /// The shortcut to set in the system.
    pub fn active(self) -> Option<Shortcut> {
        self.enabled.then_some(self.open)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_have_the_names_that_each_system_expects() {
        let shortcut = Shortcut::default();
        assert_eq!(shortcut.to_string(), "Ctrl + Alt + M");
        assert_eq!(shortcut.xdg(), "CTRL+ALT+m");
        assert_eq!(shortcut.hotkey(), "Ctrl+Alt+KeyM");
        let shortcut = Shortcut::new(Modifiers::ALT | Modifiers::SHIFT, Key::PageUp).unwrap();
        assert_eq!(shortcut.xdg(), "ALT+SHIFT+Prior");
        assert_eq!(shortcut.hotkey(), "Alt+Shift+PageUp");
    }

    #[test]
    fn keys_for_typing_are_no_shortcuts() {
        assert_eq!(Shortcut::new(Modifiers::NONE, Key::M), None);
        assert_eq!(Shortcut::new(Modifiers::SHIFT, Key::M), None);
        assert_eq!(Shortcut::new(Modifiers::CTRL, Key::Escape), None);
    }

    #[test]
    fn shortcuts_can_be_saved_and_loaded() {
        let keys = KEYS.map(|(key, ..)| key);
        for key in keys.into_iter().chain([Key::A, Key::Num7, Key::F12]) {
            let open = Shortcut::new(Modifiers::CTRL, key).unwrap();
            let saved = Shortcuts {
                enabled: true,
                open,
            };
            let text = serde_json::to_string(&saved).unwrap();
            assert_eq!(serde_json::from_str::<Shortcuts>(&text).unwrap(), saved);
        }
        assert!(serde_json::from_str::<Shortcuts>(r#"{"open": "M"}"#).is_err());
        assert_eq!(
            serde_json::from_str::<Shortcuts>("{}").unwrap(),
            Shortcuts::default()
        );
    }
}
