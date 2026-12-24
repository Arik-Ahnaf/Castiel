//! The main window: the menubar, the tabs, the current page, and the settings and About windows.

use std::time::Duration;

use eframe::egui::{
    Align2, Context, Event, FontId, Rect, Stroke, StrokeKind, Ui, UserAttentionType, Vec2,
    ViewportBuilder, ViewportClass, ViewportCommand, ViewportId, WindowLevel, pos2, vec2,
};
use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};

use crate::about::AboutWindow;
use crate::background::{self, Background, Request};
use crate::canvas_size::{CanvasSizeDialog, Choice};
use crate::components::{IconButton, segmented, text_size};
use crate::editor::{Editor, EditorAction, OutputAction, Tool};
use crate::export::Exporter;
use crate::fonts;
use crate::icons::Icon;
use crate::import::{Imported, Importer};
use crate::menubar::{self, Available, MenuAction};
use crate::message::MessageLine;
use crate::settings::{Closed, Settings, SettingsWindow};
use crate::settings_file::SettingsFile;
use crate::shortcut::Shortcut;
use crate::theme::Theme;
use crate::update::{Restart, Updater};
use crate::window::{self, EscapeKey};

/// The size of the main window in the design, which is also its smallest size.
pub const WINDOW_SIZE: Vec2 = vec2(500.0, 500.0);

/// How long none of the app's windows may have the focus before they hide, in seconds. The
/// focus is nowhere for a moment while it moves from one of them to the other.
const FOCUS_DELAY: f64 = 0.15;
/// When a new window is surely on the screen, in seconds after it was created.
const SHOW_TIME: f64 = 0.5;
/// How many frames the main window outlives its other windows. eframe stops handling windows
/// once one of them is gone after closing, which would leave the other one on the screen.
const CLOSE_FRAMES: u8 = 3;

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
    /// `None` in tests, which don't save settings.
    settings_file: Option<SettingsFile>,
    importer: Importer,
    exporter: Exporter,
    messages: MessageLine,
    pub updater: Updater,
    /// Present while the settings window is open.
    settings_window: Option<SettingsWindow>,
    /// Present while the About window is open.
    about_window: Option<AboutWindow>,
    /// Present while the dialog for the canvas size is open.
    canvas_size: Option<CanvasSizeDialog>,
    /// Whether one of these two has the focus.
    child_focused: bool,
    /// `None` in tests, where the window can't hide.
    background: Option<Background>,
    /// The shortcut that the background was last asked to set.
    shortcut: Option<Shortcut>,
    hidden: bool,
    /// Whether the window stays open when the user clicks somewhere else. Not saved.
    pinned: bool,
    /// Whether the window only closes so that a new one opens in front of the others.
    reopening: bool,
    /// Frames until a hidden window closes, on systems that can't hide it.
    close_in: Option<u8>,
    /// Whether the window is surely on the screen, so that others open in front of it.
    settled: bool,
    quitting: bool,
    /// The size of the window when it was last shown, without the UI scale.
    pub window_size: Vec2,
    focus: Focus,
    escape: EscapeKey,
    #[cfg(target_os = "linux")]
    clipboard: Option<arboard::Clipboard>,
}

/// Whether the user is working in one of the app's windows.
#[derive(Default)]
struct Focus {
    /// Set once a window has the focus, so that one that never gets it stays open.
    gained: bool,
    /// When all windows lost it, in egui's time.
    lost_at: Option<f64>,
}

impl App {
    /// With `demo`, starts with the sample meme from the design.
    pub fn new(ctx: &Context, demo: bool) -> Self {
        let mut app = Self::without_window(demo, None);
        app.open(ctx);
        app
    }

    /// The app before it has a window.
    pub fn without_window(demo: bool, background: Option<Background>) -> Self {
        Self {
            page: Page::default(),
            editor: if demo {
                Editor::demo()
            } else {
                Editor::default()
            },
            settings: Settings::default(),
            settings_file: None,
            importer: Importer::default(),
            exporter: Exporter::default(),
            messages: MessageLine::default(),
            updater: Updater::default(),
            settings_window: None,
            about_window: None,
            canvas_size: None,
            child_focused: false,
            background,
            shortcut: None,
            hidden: true,
            pinned: false,
            reopening: false,
            close_in: None,
            settled: false,
            quitting: false,
            window_size: WINDOW_SIZE,
            focus: Focus::default(),
            escape: EscapeKey::default(),
            #[cfg(target_os = "linux")]
            clipboard: None,
        }
    }

    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// A pinned window also stays above others, except on Wayland, where apps can't ask for that.
    pub fn window_level(&self) -> WindowLevel {
        if self.pinned {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        }
    }

    /// The smallest size of the window, without the UI scale.
    pub fn min_window_size(&self) -> Vec2 {
        WINDOW_SIZE * self.settings.ui_scale.factor()
    }

    /// Prepares a new window, which shows everything as it was when the last one closed.
    pub fn open(&mut self, ctx: &Context) {
        egui_extras::install_image_loaders(ctx);
        fonts::install(ctx, self.settings.ui_font);
        self.settings.theme.theme().apply(ctx);
        ctx.set_zoom_factor(self.settings.ui_scale.factor());
        if let Some(background) = &self.background {
            background.set_window(ctx);
        }
        self.shown();
    }

    fn shown(&mut self) {
        self.hidden = false;
        self.close_in = None;
        self.settled = self.background.is_none();
        self.focus = Focus::default();
        self.escape = EscapeKey::default();
    }

    /// Waits until a closed window has to open again. Returns false if the app has to end.
    pub fn wait(&mut self) -> bool {
        if std::mem::take(&mut self.reopening) && !self.quitting {
            return true;
        }
        let background = self.background.as_ref().filter(|it| it.can_hide());
        !self.quitting && background.is_some_and(|it| it.wait() == Request::Show)
    }

    /// The program to start after an update, once this one has ended.
    pub fn restart(&self) -> Option<&Restart> {
        self.updater.installed()
    }

    /// Hides the window, and keeps everything that is being worked on.
    fn hide(&mut self, ctx: &Context) {
        if !self.background.as_ref().is_some_and(Background::can_hide) {
            return;
        }
        self.hidden = true;
        self.editor.stop_drag();
        // Wayland can't hide windows, so there the window closes and a new one opens later.
        if cfg!(windows) {
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(false));
        } else {
            self.close_in = Some(CLOSE_FRAMES);
        }
    }

    /// Brings the window in front of the others, which may cover it while it is pinned.
    fn raise(&mut self, ctx: &Context, frame: &eframe::Frame) {
        if !is_wayland(frame) {
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
            return;
        }
        let focused = ctx.input(|input| {
            let mut windows = input.raw.viewports.values();
            windows.any(|window| window.focused == Some(true))
        });
        // A window that just opened gets the focus soon.
        if focused || !self.settled {
            return;
        }
        let has_children = self.settings_window.is_some() || self.about_window.is_some();
        if has_children || self.needs_window() {
            let attention = ViewportCommand::RequestUserAttention(UserAttentionType::Informational);
            ctx.send_viewport_cmd_to(ViewportId::ROOT, attention);
            return;
        }
        // Wayland doesn't let windows come to the front, but new ones open there. This doesn't
        // wait for more frames, because a covered window doesn't get any.
        self.hidden = true;
        self.reopening = true;
        self.editor.stop_drag();
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
    }

    /// Closes the hidden window, a few frames after the settings window is gone.
    fn close_hidden(&mut self, ctx: &Context) {
        match self.close_in {
            Some(0) => {
                self.close_in = None;
                ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
            }
            Some(frames) => self.close_in = Some(frames - 1),
            None => {}
        }
    }

    fn quit(&mut self, ctx: &Context) {
        self.quitting = true;
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
    }

    /// Handles the tray icon, the shortcut, and closing the window. On Windows, this also
    /// runs while the window is hidden.
    fn handle_requests(&mut self, ctx: &Context, frame: &eframe::Frame) {
        // A window that is closing leaves the requests for the next one.
        while cfg!(windows) || !self.hidden {
            match self.background.as_ref().and_then(Background::poll) {
                Some(Request::Show) => {
                    if let Some(window) = &mut self.settings_window {
                        window.stop_recording();
                    }
                    if self.hidden {
                        self.shown();
                        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(true));
                    }
                    self.raise(ctx, frame);
                }
                Some(Request::Quit) => self.quit(ctx),
                None => break,
            }
        }
        // For example with Alt+F4.
        let closed = ctx.input(|input| input.viewport().close_requested());
        if closed
            && !self.quitting
            && (cfg!(windows) || !self.hidden)
            && self.background.as_ref().is_some_and(Background::can_hide)
        {
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::CancelClose);
            self.hide(ctx);
        }
    }

    /// Whether something is open that takes the focus, or that needs the window to finish.
    fn needs_window(&self) -> bool {
        self.background.as_ref().is_some_and(Background::is_asking)
            || self.importer.is_picking()
            || self.exporter.is_saving()
            || self.updater.is_updating()
    }

    /// Hides the window once the user clicked somewhere else, unless it is pinned.
    fn hide_without_focus(&mut self, ctx: &Context) {
        if self.pinned || self.needs_window() {
            self.focus = Focus::default();
            return;
        }
        let (now, focused, dropping, dropped) = ctx.input(|input| {
            (
                input.time,
                input.viewport().focused == Some(true),
                !input.raw.hovered_files.is_empty(),
                !input.raw.dropped_files.is_empty(),
            )
        });
        let focused = focused || self.child_focused;
        if dropped {
            self.focus = Focus::default();
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
        } else if focused {
            self.focus = Focus {
                gained: true,
                lost_at: None,
            };
        } else if self.focus.gained {
            // Maybe an image is being dragged here from another window.
            if self.focus.lost_at.is_none() || dropping || background::mouse_is_down() {
                self.focus.lost_at = Some(now);
            }
            let left = FOCUS_DELAY - (now - self.focus.lost_at.unwrap_or(now));
            if left <= 0.0 {
                self.hide(ctx);
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(left));
            }
        }
    }

    /// Uses the settings that were saved, before the first window opens.
    pub fn load_settings(&mut self, file: Option<SettingsFile>) {
        self.settings_file = file;
        match self.settings_file.as_ref().map(SettingsFile::load) {
            Some(Ok(settings)) => self.settings = settings,
            Some(Err(error)) => {
                let text = format!("The settings couldn't be read: {error}");
                self.messages.error(text);
            }
            None => {}
        }
        self.window_size = self.min_window_size();
    }

    fn save_settings(&mut self) {
        let saved = self
            .settings_file
            .as_ref()
            .map(|file| file.save(&self.settings));
        if let Some(Err(error)) = saved {
            let text = format!("The settings couldn't be saved: {error}");
            self.messages.error(text);
        }
    }

    /// Turns on checking for updates, unless the user turned it off.
    pub fn start_updater(&mut self, ctx: &Context) {
        let skipped = self.settings.skipped_update.clone();
        self.updater.start(ctx, self.settings.auto_update, skipped);
    }

    pub fn show(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        let theme = Theme::of(ui.ctx());
        let window = ui.max_rect();
        if let Some(background) = &self.background {
            let left = SHOW_TIME - ui.input(|input| input.time);
            if left <= 0.0 {
                self.settled = true;
                // The desktop may ask about the shortcut, and its dialog must not end up behind
                // the window.
                let wanted = self.settings.shortcuts.active();
                if self.shortcut != wanted {
                    background.set_shortcut(wanted);
                    self.shortcut = wanted;
                }
                if background.was_refused() {
                    self.settings.shortcuts.enabled = false;
                    self.shortcut = None;
                    self.save_settings();
                    self.messages
                        .error("The shortcut couldn't be set".to_owned());
                }
            } else {
                ui.request_repaint_after(Duration::from_secs_f64(left));
            }
        }
        self.window_size = window.size() * ui.ctx().zoom_factor();
        window::background(ui);

        let leaves_text_tool = self.page == Page::Edit && self.editor.tool == Tool::Text;
        let has_dialog = self.updater.is_open() || self.canvas_size.is_some();
        if self.escape.pressed(ui.ctx()) && !leaves_text_tool && !has_dialog {
            self.hide(ui.ctx());
        }

        self.updater.show(ui.ctx(), self.editor.document.is_some());
        match self.updater.take_answer() {
            Some(Ok(text)) => self.messages.info(ui.ctx(), text),
            Some(Err(text)) => self.messages.error(text),
            None => {}
        }
        if let Some(skipped) = self.updater.skipped()
            && self.settings.skipped_update.as_ref() != Some(skipped)
        {
            self.settings.skipped_update = Some(skipped.clone());
            self.save_settings();
        }
        let has_dialog = self.updater.is_open() || self.canvas_size.is_some();
        if !self.updater.is_open() {
            self.show_canvas_size(ui.ctx());
        }
        if has_dialog {
            // The dialog has handled its keys, and the page behind it must not get any.
            ui.input_mut(|input| input.events.retain(|event| !is_typed(event)));
        }

        self.add_images(ui.ctx());
        self.exporter.update(ui.ctx(), &mut self.messages);

        let available = Available {
            has_image: self.editor.document.is_some(),
            has_selection: self.editor.selected.is_some(),
            can_undo: self.editor.can_undo(),
            can_redo: self.editor.can_redo(),
            can_check_for_updates: !self.updater.is_checking() && !self.updater.is_open(),
        };
        let clicked = menubar::show(ui, window.min + vec2(20.0, 10.0), available);
        // egui may lay out a frame twice, and reports clicks both times.
        let clicked = clicked.filter(|_| ui.ctx().current_pass_index() == 0);
        if let Some(action) = clicked.or_else(|| menubar::pressed(ui.ctx())) {
            self.run_menu_action(action, ui.ctx(), frame);
        }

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
        let clicked = ui.put(gear, button).clicked();
        if clicked && ui.ctx().current_pass_index() == 0 {
            self.settings_window = match self.settings_window {
                Some(_) => None,
                None => Some(SettingsWindow::new(self.settings.clone())),
            };
        }

        let pin = Rect::from_center_size(gear.center() - vec2(28.0, 0.0), Vec2::splat(28.0));
        let button = IconButton::new(Icon::Thumbtack, "Pin window")
            .size(28.0)
            .icon_size(20.0)
            .bare()
            .selected(self.pinned);
        let clicked = ui.put(pin, button).clicked();
        if clicked && ui.ctx().current_pass_index() == 0 {
            self.pinned = !self.pinned;
            let level = ViewportCommand::WindowLevel(self.window_level());
            ui.ctx().send_viewport_cmd_to(ViewportId::ROOT, level);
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
                    Some(EditorAction::Output(action)) => self.output(action, ui.ctx(), frame),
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
        } else if self.updater.is_checking() {
            Some("Checking for updates...")
        } else {
            None
        };
        self.messages.show(ui, message, busy);

        self.escape.update(ui.ctx());
        window::resize_edges(ui);
        if self.page == Page::Edit {
            window::expander(ui);
        }
        self.child_focused = false;
        self.show_settings(ui.ctx());
        self.show_about(ui.ctx());

        if self.updater.installed().is_some() {
            self.quit(ui.ctx());
        } else if !self.hidden {
            self.hide_without_focus(ui.ctx());
        }
        self.close_hidden(ui.ctx());
        if self.hidden || self.quitting {
            // The window only closes in the next frame.
            ui.request_repaint();
        }
        if busy.is_some() || self.importer.is_picking() || self.exporter.is_saving() {
            // Threads that were started before the window was last hidden can't wake this one.
            ui.request_repaint_after(Duration::from_millis(100));
        }
    }

    /// Handles pasted and dropped images, and adds those that are ready.
    fn add_images(&mut self, ctx: &Context) {
        if self.importer.take_dropped_files(ctx, &mut self.messages) {
            self.page = Page::Edit;
        }
        if self.page == Page::Edit {
            let typing = ctx.egui_wants_keyboard_input();
            let copied = self.editor.copied_text();
            self.importer
                .handle_paste(ctx, &mut self.messages, typing, copied);
        }
        for item in self.importer.finished(&mut self.messages) {
            match item {
                Imported::Image(picture) => self.editor.add_image(picture),
                Imported::PastedImage(picture) => self.editor.paste_image(picture),
                Imported::CopiedLayer => self.editor.paste_layer(),
            }
        }
    }

    fn output(&mut self, action: OutputAction, ctx: &Context, frame: &eframe::Frame) {
        self.exporter.start(
            action,
            self.editor.document.as_ref(),
            &self.settings,
            ctx,
            frame,
            &mut self.messages,
        );
    }

    fn run_menu_action(&mut self, action: MenuAction, ctx: &Context, frame: &eframe::Frame) {
        match action {
            MenuAction::New => self.editor.clear(),
            MenuAction::OpenImage => self.importer.pick(ctx, frame),
            MenuAction::Export => self.output(OutputAction::Export, ctx, frame),
            MenuAction::CanvasSize => {
                let document = self.editor.document.as_ref();
                self.canvas_size = document.map(|it| CanvasSizeDialog::new(it.size));
            }
            MenuAction::Undo => self.editor.undo(),
            MenuAction::Redo => self.editor.redo(),
            MenuAction::Cut => self.editor.cut(ctx),
            MenuAction::Copy => {
                self.editor.copy(ctx);
            }
            MenuAction::Paste => {
                let copied = self.editor.copied_text();
                self.importer.paste(ctx, &mut self.messages, copied);
            }
            MenuAction::Delete => self.editor.delete(),
            MenuAction::Exit => return self.quit(ctx),
            MenuAction::CheckForUpdates => {
                self.messages.clear();
                return self.updater.check_now(ctx);
            }
            MenuAction::KeyboardShortcuts => {
                let settings = &self.settings;
                self.settings_window
                    .get_or_insert_with(|| SettingsWindow::new(settings.clone()))
                    .show_shortcuts();
                return ctx.send_viewport_cmd_to(settings_id(), ViewportCommand::Focus);
            }
            MenuAction::About => {
                self.about_window.get_or_insert_default();
                return ctx.send_viewport_cmd_to(about_id(), ViewportCommand::Focus);
            }
        }
        // Everything else changes the meme, so show it.
        self.page = Page::Edit;
    }

    fn show_canvas_size(&mut self, ctx: &Context) {
        let Some(dialog) = &mut self.canvas_size else {
            return;
        };
        let Some(choice) = dialog.show(ctx) else {
            return;
        };
        if let (Choice::Set(size), Some(document)) = (choice, &mut self.editor.document) {
            document.set_size(size);
        }
        self.canvas_size = None;
        ctx.request_repaint();
    }

    fn show_settings(&mut self, ctx: &Context) {
        let level = self.window_level();
        let visible = self.settled && !self.hidden;
        let Some(window) = self.settings_window.as_mut().filter(|_| visible) else {
            return;
        };
        let builder = ViewportBuilder::default()
            .with_title("Castiel settings")
            .with_app_id("castiel")
            .with_inner_size(SettingsWindow::SIZE)
            .with_min_inner_size(SettingsWindow::SIZE)
            .with_window_level(level);
        let closed = ctx.show_viewport_immediate(settings_id(), builder, |ui, class| {
            if class == ViewportClass::EmbeddedWindow {
                ui.set_min_size(SettingsWindow::SIZE);
            }
            let closed = window.show(ui);
            let (focused, by_system) = ui.input(|input| {
                let window = input.viewport();
                (window.focused == Some(true), window.close_requested())
            });
            self.child_focused |= focused;
            closed.or(by_system.then_some(Closed::Canceled))
        });

        if closed == Some(Closed::Saved) {
            let settings = window.draft.clone();
            self.apply_settings(ctx, settings);
        }
        if closed.is_some() {
            self.settings_window = None;
        }
    }

    fn show_about(&mut self, ctx: &Context) {
        let level = self.window_level();
        let visible = self.settled && !self.hidden;
        let Some(window) = self.about_window.as_mut().filter(|_| visible) else {
            return;
        };
        let builder = ViewportBuilder::default()
            .with_title("About Castiel")
            .with_app_id("castiel")
            .with_inner_size(AboutWindow::SIZE)
            .with_min_inner_size(AboutWindow::SIZE)
            .with_window_level(level)
            .with_resizable(false);
        let closed = ctx.show_viewport_immediate(about_id(), builder, |ui, class| {
            if class == ViewportClass::EmbeddedWindow {
                ui.set_min_size(AboutWindow::SIZE);
            }
            let closed = window.show(ui);
            let (focused, by_system) = ui.input(|input| {
                let window = input.viewport();
                (window.focused == Some(true), window.close_requested())
            });
            self.child_focused |= focused;
            closed || by_system
        });
        if closed {
            self.about_window = None;
        }
    }

    fn apply_settings(&mut self, ctx: &Context, settings: Settings) {
        self.messages.clear();
        if settings.ui_font != self.settings.ui_font {
            fonts::install(ctx, settings.ui_font);
        }
        if settings.ui_scale != self.settings.ui_scale {
            ctx.set_zoom_factor(settings.ui_scale.factor());
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(WINDOW_SIZE));
        }
        self.updater.set_auto_update(ctx, settings.auto_update);
        settings.theme.theme().apply(ctx);
        self.settings = Settings {
            // Maybe it changed while the settings window was open.
            skipped_update: self.settings.skipped_update.take(),
            ..settings
        };
        self.save_settings();
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        self.handle_requests(ctx, frame);
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.show(ui, frame);
    }

    /// Copies text and images in a way that lasts when the window closes.
    #[cfg(target_os = "linux")]
    fn output_hook(&mut self, _ctx: &Context, output: &mut eframe::egui::FullOutput) {
        if self.background.is_none() {
            return;
        }
        use eframe::egui::OutputCommand;
        output.platform_output.commands.retain(|command| {
            if matches!(command, OutputCommand::OpenUrl(_)) {
                return true;
            }
            if self.clipboard.is_none() {
                self.clipboard = arboard::Clipboard::new().ok();
            }
            let Some(clipboard) = &mut self.clipboard else {
                return true;
            };
            let copied = match command {
                OutputCommand::CopyText(text) => clipboard.set_text(text.as_str()),
                OutputCommand::CopyImage(image) => {
                    let pixels = image.pixels().iter();
                    let bytes = pixels.flat_map(|pixel| pixel.to_srgba_unmultiplied());
                    clipboard.set_image(arboard::ImageData {
                        width: image.width(),
                        height: image.height(),
                        bytes: bytes.collect(),
                    })
                }
                _ => return true,
            };
            copied.is_err()
        });
    }

    /// The corners of the window are transparent.
    fn clear_color(&self, _visuals: &eframe::egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }
}

fn settings_id() -> ViewportId {
    ViewportId::from_hash_of("settings")
}

fn about_id() -> ViewportId {
    ViewportId::from_hash_of("about")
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
fn can_drop(frame: &eframe::Frame) -> bool {
    !is_wayland(frame)
}

fn is_wayland(frame: &eframe::Frame) -> bool {
    let display = frame.display_handle().map(|display| display.as_raw());
    matches!(display, Ok(RawDisplayHandle::Wayland(_)))
}
