//! The settings window.
//!
//! Changes are made to a draft, and only take effect with Save.

use eframe::egui::{Event, Key, Rect, ScrollArea, Sense, Ui, UiBuilder, Vec2, pos2, vec2};
use semver::Version;
use serde::{Deserialize, Serialize};

use crate::components::{
    Button, Dropdown, IconButton, labeled, labeled_toggle, section_header, shortcut_recorder,
};
use crate::fonts::FontChoice;
use crate::icons::Icon;
use crate::shortcut::{Shortcut, Shortcuts};
use crate::theme::{Theme, ThemeChoice};
use crate::window::EscapeKey;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiScale {
    Small,
    #[default]
    Medium,
    Large,
}

impl UiScale {
    pub fn factor(self) -> f32 {
        match self {
            Self::Small => 0.85,
            Self::Medium => 1.0,
            Self::Large => 1.25,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    #[default]
    Png,
    Jpg,
    Webp,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PreviewQuality {
    Low,
    #[default]
    Medium,
    High,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    #[default]
    ImgFlip,
    JustMeme,
    Giphy,
    Memegen,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SaveFolder {
    #[default]
    Pictures,
    Downloads,
    Documents,
}

/// All settings, as they are saved.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeChoice,
    pub ui_font: FontChoice,
    pub ui_scale: UiScale,
    pub caption_font: FontChoice,
    pub export_format: ExportFormat,
    pub snap_to_guides: bool,
    pub shortcuts: Shortcuts,
    pub preview_quality: PreviewQuality,
    pub image_cache_mb: u32,
    pub use_gpu: bool,
    pub default_provider: Provider,
    pub save_folder: SaveFolder,
    pub auto_update: bool,
    /// Don't offer this version again. Set in the update dialog.
    pub skipped_update: Option<Version>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::default(),
            ui_font: FontChoice::default(),
            ui_scale: UiScale::default(),
            caption_font: FontChoice::default(),
            export_format: ExportFormat::default(),
            snap_to_guides: true,
            shortcuts: Shortcuts::default(),
            preview_quality: PreviewQuality::default(),
            image_cache_mb: 256,
            use_gpu: true,
            default_provider: Provider::default(),
            save_folder: SaveFolder::default(),
            auto_update: true,
            skipped_update: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Appearance,
    Editor,
    Performance,
    Advanced,
}

impl Section {
    const ALL: [(Self, Icon, &'static str); 4] = [
        (Self::Appearance, Icon::Display, "Appearance"),
        (Self::Editor, Icon::PenRuler, "Editor"),
        (Self::Performance, Icon::Gauge, "Performance"),
        (Self::Advanced, Icon::Sliders, "Advanced"),
    ];
}

pub struct SettingsWindow {
    pub draft: Settings,
    current: Section,
    /// Set for one frame after a sidebar button is clicked.
    jump_to: Option<Section>,
    /// Whether the next keys become the shortcut.
    recording: bool,
    escape: EscapeKey,
}

/// How the settings window was closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    Saved,
    Canceled,
}

impl SettingsWindow {
    pub const SIZE: Vec2 = vec2(300.0, 380.0);
    const SECTION_GAP: f32 = 36.0;

    pub fn new(settings: Settings) -> Self {
        Self {
            draft: settings,
            current: Section::Appearance,
            jump_to: None,
            recording: false,
            escape: EscapeKey::default(),
        }
    }

    /// Shows the window's content. Save and Esc close the window.
    pub fn show(&mut self, ui: &mut Ui) -> Option<Closed> {
        let window = ui.max_rect();
        self.record_shortcut(ui);
        let escape = self.escape.pressed(ui.ctx());
        let theme = Theme::of(ui.ctx());
        ui.painter().rect_filled(window, 0, theme.window);

        self.scroll_area(ui, window);
        self.sidebar(ui, window);

        let save = Rect::from_min_size(window.right_bottom() - vec2(90.0, 40.0), Button::SIZE);
        let saved = ui.put(save, Button::new("Save")).clicked();
        self.escape.update(ui.ctx());
        if saved {
            Some(Closed::Saved)
        } else {
            escape.then_some(Closed::Canceled)
        }
    }

    /// Takes all keys while a shortcut is recorded. Esc stops it.
    fn record_shortcut(&mut self, ui: &Ui) {
        if !self.recording {
            return;
        }
        let (events, focused) = ui.input_mut(|input| {
            let is_typed = |event: &mut Event| matches!(event, Event::Key { .. } | Event::Text(_));
            let events: Vec<_> = input.events.extract_if(.., is_typed).collect();
            (events, input.viewport().focused != Some(false))
        });
        if let Some(shortcut) = events.iter().find_map(Shortcut::pressed) {
            self.draft.shortcuts.open = shortcut;
            self.recording = false;
        }
        let is_escape = |event: &Event| {
            let key = Key::Escape;
            matches!(event, Event::Key { key: it, pressed: true, .. } if *it == key)
        };
        if !focused || events.iter().any(is_escape) {
            self.recording = false;
        }
    }

    /// Scrolls to the settings for shortcuts.
    pub fn show_shortcuts(&mut self) {
        self.jump_to = Some(Section::Editor);
    }

    /// Ends recording because the current shortcut was pressed, which the system keeps for
    /// itself.
    pub fn stop_recording(&mut self) {
        self.recording = false;
    }

    fn sidebar(&mut self, ui: &mut Ui, window: Rect) {
        let theme = Theme::of(ui.ctx());
        let bar = Rect::from_min_size(
            pos2(window.left(), window.center().y - 70.0),
            vec2(32.0, 140.0),
        );
        ui.painter().rect_filled(bar, 4, theme.panel);
        for (index, (section, icon, label)) in Section::ALL.into_iter().enumerate() {
            let rect = Rect::from_min_size(
                bar.min + vec2(2.0, 8.0 + 32.0 * index as f32),
                Vec2::splat(28.0),
            );
            let button = IconButton::new(icon, label)
                .size(28.0)
                .icon_size(20.0)
                .bare()
                .selected(self.current == section);
            if ui.put(rect, button).clicked() {
                self.jump_to = Some(section);
            }
        }
    }

    fn scroll_area(&mut self, ui: &mut Ui, window: Rect) {
        let theme = Theme::of(ui.ctx());
        let area = Rect::from_min_max(window.min, window.max - vec2(10.0, 50.0));
        let bar = Rect::from_min_max(
            pos2(area.right() - 4.0, area.top() + 20.0),
            pos2(area.right(), area.bottom() - 10.0),
        );
        ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
            let scroll = &mut ui.spacing_mut().scroll;
            *scroll = eframe::egui::style::ScrollStyle::solid();
            scroll.bar_width = 4.0;
            scroll.bar_inner_margin = 0.0;
            scroll.fade.strength = 0.0;
            let visuals = ui.visuals_mut();
            visuals.extreme_bg_color = theme.panel;
            visuals.widgets.inactive.corner_radius = 2.into();
            visuals.widgets.hovered.corner_radius = 2.into();
            visuals.widgets.active.corner_radius = 2.into();

            let output = ScrollArea::vertical()
                .auto_shrink(false)
                .scroll_bar_rect(bar)
                .show(ui, |ui| {
                    ui.add_space(20.0);
                    // Centered in the window, not in the space beside the scroll bar.
                    let left = (window.width() - 150.0) / 2.0;
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        ui.add_space(left);
                        ui.vertical(|ui| self.sections(ui)).inner
                    })
                    .inner
                });

            // The last section can't scroll to the top, so the end counts as reaching it.
            let tops = output.inner;
            let at_end = output.state.clamped_offset().y + output.inner_rect.height()
                >= output.content_size.y - 1.0;
            let middle = output.inner_rect.top() + output.inner_rect.height() / 3.0;
            self.current = if at_end {
                Section::Advanced
            } else {
                tops.into_iter()
                    .rev()
                    .find(|(_, top)| *top <= middle)
                    .map_or(Section::Appearance, |(section, _)| section)
            };
        });
    }

    /// Shows all sections. Returns where each of them starts.
    fn sections(&mut self, ui: &mut Ui) -> [(Section, f32); 4] {
        let jump_to = self.jump_to.take();
        Section::ALL.map(|(section, _, title)| {
            let top = ui.cursor().top();
            section_header(ui, title);
            ui.add_space(12.0);
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 10.0;
                match section {
                    Section::Appearance => self.appearance(ui),
                    Section::Editor => self.editor(ui),
                    Section::Performance => self.performance(ui),
                    Section::Advanced => self.advanced(ui),
                }
            });
            let gap = if section == Section::Advanced {
                20.0
            } else {
                Self::SECTION_GAP
            };
            ui.allocate_exact_size(vec2(150.0, gap), Sense::hover());
            if jump_to == Some(section) {
                let target =
                    Rect::from_min_size(pos2(ui.min_rect().left(), top - 20.0), Vec2::ZERO);
                ui.scroll_to_rect(target, Some(eframe::egui::Align::Min));
            }
            (section, top)
        })
    }

    fn appearance(&mut self, ui: &mut Ui) {
        let draft = &mut self.draft;
        let themes = [(ThemeChoice::Pastel, "Pastel"), (ThemeChoice::Dark, "Dark")];
        let scales = [
            (UiScale::Small, "Small"),
            (UiScale::Medium, "Medium"),
            (UiScale::Large, "Large"),
        ];
        dropdown(ui, "Change theme", &themes, &mut draft.theme);
        dropdown(ui, "Change font", &FontChoice::ALL, &mut draft.ui_font);
        dropdown(ui, "UI scale", &scales, &mut draft.ui_scale);
    }

    fn editor(&mut self, ui: &mut Ui) {
        let draft = &mut self.draft;
        let formats = [
            (ExportFormat::Png, "PNG"),
            (ExportFormat::Jpg, "JPG"),
            (ExportFormat::Webp, "WebP"),
        ];
        dropdown(
            ui,
            "Caption font",
            &FontChoice::ALL,
            &mut draft.caption_font,
        );
        dropdown(ui, "Export format", &formats, &mut draft.export_format);
        labeled_toggle(ui, "Snap to guides", &mut draft.snap_to_guides);
        let shortcuts = &mut draft.shortcuts;
        labeled_toggle(ui, "Shortcuts", &mut shortcuts.enabled);
        self.recording &= shortcuts.enabled;
        labeled(ui, "Open editor", |ui| {
            let keys = shortcuts.open.to_string();
            let recording = &mut self.recording;
            shortcut_recorder(ui, "Record shortcut", &keys, recording, shortcuts.enabled)
        });
    }

    fn performance(&mut self, ui: &mut Ui) {
        let draft = &mut self.draft;
        let qualities = [
            (PreviewQuality::Low, "Low"),
            (PreviewQuality::Medium, "Medium"),
            (PreviewQuality::High, "High"),
        ];
        let caches = [
            (128, "128 MB"),
            (256, "256 MB"),
            (512, "512 MB"),
            (1024, "1 GB"),
        ];
        dropdown(
            ui,
            "Preview quality",
            &qualities,
            &mut draft.preview_quality,
        );
        dropdown(ui, "Image cache", &caches, &mut draft.image_cache_mb);
        labeled_toggle(ui, "Use GPU", &mut draft.use_gpu);
    }

    fn advanced(&mut self, ui: &mut Ui) {
        let draft = &mut self.draft;
        let providers = [
            (Provider::ImgFlip, "ImgFlip"),
            (Provider::JustMeme, "JustMeme.wtf"),
            (Provider::Giphy, "Giphy"),
            (Provider::Memegen, "Memegen.link"),
        ];
        let folders = [
            (SaveFolder::Pictures, "Pictures"),
            (SaveFolder::Downloads, "Downloads"),
            (SaveFolder::Documents, "Documents"),
        ];
        dropdown(
            ui,
            "Default provider",
            &providers,
            &mut draft.default_provider,
        );
        dropdown(ui, "Save folder", &folders, &mut draft.save_folder);
        labeled_toggle(ui, "Auto update", &mut draft.auto_update);
    }
}

fn dropdown<T: Copy + PartialEq>(ui: &mut Ui, label: &str, options: &[(T, &str)], value: &mut T) {
    labeled(ui, label, |ui| {
        Dropdown::new(label, options).show(ui, value)
    });
}
