//! The main window: the tabs, the current page and the settings window.

use eframe::egui::{
    Align2, Context, Event, FontId, Rect, Stroke, StrokeKind, Ui, Vec2, ViewportBuilder,
    ViewportClass, ViewportCommand, ViewportId, pos2, vec2,
};
use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};

use crate::components::{IconButton, segmented, text_size};
use crate::editor::{Editor, EditorAction};
use crate::export::Exporter;
use crate::fonts;
use crate::icons::Icon;
use crate::import::Importer;
use crate::message::MessageLine;
use crate::settings::{Settings, SettingsWindow};
use crate::theme::Theme;
use crate::update::Updater;

/// The size of the main window in the design, which is also its smallest size.
pub const WINDOW_SIZE: Vec2 = vec2(500.0, 500.0);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Edit,
    Browse,
}

pub struct App {
    page: Page,
    pub editor: Editor,
    pub settings: Settings,
    importer: Importer,
    exporter: Exporter,
    messages: MessageLine,
    pub updater: Updater,
    /// Present while the settings window is open.
    settings_window: Option<SettingsWindow>,
}

impl App {
    /// With `demo`, starts with the sample meme from the design.
    pub fn new(ctx: &Context, demo: bool) -> Self {
        egui_extras::install_image_loaders(ctx);
        let app = Self {
            page: Page::default(),
            editor: if demo {
                Editor::demo()
            } else {
                Editor::default()
            },
            settings: Settings::default(),
            importer: Importer::default(),
            exporter: Exporter::default(),
            messages: MessageLine::default(),
            updater: Updater::default(),
            settings_window: None,
        };
        fonts::install(ctx, app.settings.ui_font);
        app.settings.theme.theme().apply(ctx);
        app
    }

    /// Turns on checking for updates, unless the user turned it off.
    pub fn start_updater(&mut self, ctx: &Context) {
        self.settings.auto_update = self.updater.start(ctx);
    }

    pub fn show(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        let theme = Theme::of(ui.ctx());
        let window = ui.max_rect();
        ui.painter().rect_filled(window, 0, theme.window);

        self.updater.show(ui.ctx(), self.editor.document.is_some());
        if self.updater.is_open() {
            // The dialog has handled its keys, and the page behind it must not get any.
            ui.input_mut(|input| input.events.retain(|event| !is_typed(event)));
        }

        self.add_images(ui.ctx());
        self.exporter.update(ui.ctx(), &mut self.messages);

        let tabs = Rect::from_min_size(
            pos2(window.center().x - 80.0, window.top() + 10.0),
            vec2(160.0, 30.0),
        );
        let pages = [(Page::Edit, "Edit"), (Page::Browse, "Browse")];
        segmented(ui, tabs, &mut self.page, pages);

        let gear = Rect::from_center_size(
            pos2(window.right() - 30.0, window.top() + 24.0),
            Vec2::splat(28.0),
        );
        let button = IconButton::new(Icon::Gear, "Settings")
            .size(28.0)
            .icon_size(20.0)
            .bare();
        if ui.put(gear, button).clicked() && self.settings_window.is_none() {
            self.settings_window = Some(SettingsWindow::new(self.settings.clone()));
        }

        ui.painter().text(
            pos2(window.right() - 20.0, window.bottom() - 15.0),
            Align2::RIGHT_CENTER,
            concat!("v", env!("CARGO_PKG_VERSION")),
            FontId::proportional(text_size::MEDIUM),
            theme.ink,
        );

        let area = Rect::from_min_max(window.min + vec2(20.0, 50.0), window.max - vec2(20.0, 30.0));
        match self.page {
            Page::Edit => {
                let font = self.settings.caption_font;
                match self.editor.show(ui, area, font, can_drop(frame)) {
                    Some(EditorAction::PickImage) => self.importer.pick(ui.ctx(), frame),
                    Some(EditorAction::Output(action)) => self.exporter.start(
                        action,
                        self.editor.document.as_ref(),
                        &self.settings,
                        ui.ctx(),
                        frame,
                        &mut self.messages,
                    ),
                    None => {}
                }
            }
            Page::Browse => {
                ui.painter().rect_filled(area, 4, theme.panel);
                ui.painter().text(
                    area.center(),
                    Align2::CENTER_CENTER,
                    "Not available yet",
                    FontId::proportional(text_size::HUGE),
                    theme.ink,
                );
            }
        }

        if ui.input(|input| !input.raw.hovered_files.is_empty()) {
            let stroke = Stroke::new(2.0, theme.selection);
            ui.painter()
                .rect_stroke(area, 4, stroke, StrokeKind::Inside);
        }

        // Below the preview, left of the version.
        let message = Rect::from_min_max(
            pos2(area.left(), area.bottom()),
            pos2(area.right() - 60.0, window.bottom()),
        );
        let busy = if self.importer.is_reading() {
            Some("Adding image...")
        } else if self.exporter.is_copying() {
            Some("Copying...")
        } else {
            None
        };
        self.messages.show(ui, message, busy);

        self.show_settings(ui.ctx());
    }

    /// Handles pasted and dropped images, and adds those that are ready.
    fn add_images(&mut self, ctx: &Context) {
        if self.importer.take_dropped_files(ctx, &mut self.messages) {
            self.page = Page::Edit;
        }
        if self.page == Page::Edit {
            let typing = ctx.egui_wants_keyboard_input();
            self.importer.handle_paste(ctx, &mut self.messages, typing);
        }
        for picture in self.importer.finished(&mut self.messages) {
            self.editor.add_image(picture);
        }
    }

    fn show_settings(&mut self, ctx: &Context) {
        let Some(window) = &mut self.settings_window else {
            return;
        };
        let builder = ViewportBuilder::default()
            .with_title("Castiel settings")
            .with_app_id("castiel")
            .with_inner_size(SettingsWindow::SIZE)
            .with_min_inner_size(SettingsWindow::SIZE);
        let id = ViewportId::from_hash_of("settings");
        let (saved, closed) = ctx.show_viewport_immediate(id, builder, |ui, class| {
            if class == ViewportClass::EmbeddedWindow {
                ui.set_min_size(SettingsWindow::SIZE);
            }
            let saved = window.show(ui);
            (saved, ui.input(|input| input.viewport().close_requested()))
        });

        if saved {
            let settings = window.draft.clone();
            self.apply_settings(ctx, settings);
        }
        if saved || closed {
            self.settings_window = None;
        }
    }

    fn apply_settings(&mut self, ctx: &Context, settings: Settings) {
        if settings.ui_font != self.settings.ui_font {
            fonts::install(ctx, settings.ui_font);
        }
        if settings.ui_scale != self.settings.ui_scale {
            ctx.set_zoom_factor(settings.ui_scale.factor());
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(WINDOW_SIZE));
        }
        self.updater.set_auto_update(ctx, settings.auto_update);
        settings.theme.theme().apply(ctx);
        self.settings = settings;
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.show(ui, frame);
    }
}

/// Whether an event comes from the keyboard, or from a shortcut such as paste.
fn is_typed(event: &Event) -> bool {
    matches!(
        event,
        Event::Key { .. }
            | Event::Text(_)
            | Event::Ime(_)
            | Event::Copy
            | Event::Cut
            | Event::Paste(_)
            | Event::PasteImage(_)
    )
}

/// Whether files can be dropped on the window. winit 0.30 doesn't support that on Wayland.
fn can_drop(window: &eframe::Frame) -> bool {
    let display = window.display_handle().map(|display| display.as_raw());
    !matches!(display, Ok(RawDisplayHandle::Wayland(_)))
}
