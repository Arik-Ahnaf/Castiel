//! The menubar: File, Edit and Help.

use eframe::egui::{
    Align2, Context, CornerRadius, FontId, Key, KeyboardShortcut, Modifiers, Popup, Pos2, Rect,
    Role, Sense, Ui, WidgetInfo, pos2, vec2,
};

use crate::components::{RADIUS, dropdown_menu, menu_divider, shortcut_item, text_size};
use crate::icons::Icon;
use crate::theme::Theme;

const HEIGHT: f32 = 30.0;
const PADDING: f32 = 3.0;
const GAP: f32 = 2.0;
/// The space on both sides of a button's label.
const LABEL_INSET: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    New,
    OpenImage,
    Export,
    Exit,
    CanvasSize,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Delete,
    KeyboardShortcuts,
    CheckForUpdates,
    About,
}

/// What can be done right now. The other entries are grayed out.
#[derive(Clone, Copy, Debug, Default)]
pub struct Available {
    pub has_image: bool,
    pub has_selection: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub can_check_for_updates: bool,
}

/// The keys of the entries that work on every page. The editor and the importer handle the
/// others.
pub fn pressed(ctx: &Context) -> Option<MenuAction> {
    let keys = [
        (Key::N, MenuAction::New),
        (Key::O, MenuAction::OpenImage),
        (Key::E, MenuAction::Export),
        (Key::Q, MenuAction::Exit),
    ];
    ctx.input_mut(|input| {
        // The pointer may be in the middle of a change, such as dragging a layer.
        if input.pointer.any_down() {
            return None;
        }
        let is_pressed = |(key, _): &(Key, MenuAction)| {
            input.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, *key))
        };
        keys.into_iter().find(is_pressed).map(|(_, action)| action)
    })
}

/// Shows the menubar with its top left corner at `corner`. Returns the entry that was clicked.
pub fn show(ui: &mut Ui, corner: Pos2, available: Available) -> Option<MenuAction> {
    let theme = Theme::of(ui.ctx());
    let menus: [(&str, &str, Menu); 3] = [
        ("File", "File menu", file_menu),
        ("Edit", "Edit menu", edit_menu),
        ("Help", "Help menu", help_menu),
    ];

    let font = FontId::proportional(text_size::MEDIUM);
    let mut left = corner.x + PADDING;
    let buttons = menus.map(|(title, label, menu)| {
        let galley = ui
            .painter()
            .layout_no_wrap(title.to_owned(), font.clone(), theme.ink);
        let size = vec2(
            galley.size().x.round() + 2.0 * LABEL_INSET,
            HEIGHT - 2.0 * PADDING,
        );
        let rect = Rect::from_min_size(pos2(left, corner.y + PADDING), size);
        left = rect.right() + GAP;
        (rect, title, label, menu)
    });
    let bar = Rect::from_min_max(corner, pos2(left - GAP + PADDING, corner.y + HEIGHT));
    ui.painter().rect_filled(bar, RADIUS, theme.panel);

    let responses = buttons
        .map(|(rect, _, label, _)| ui.interact(rect, ui.scope_id().with(label), Sense::click()));
    let popups = responses.each_ref().map(Popup::default_response_id);
    // Once a menu is open, pointing at another title is enough to open that one.
    if popups.iter().any(|id| Popup::is_id_open(ui.ctx(), *id)) {
        for (response, popup) in responses.iter().zip(popups) {
            if response.hovered() && !Popup::is_id_open(ui.ctx(), popup) {
                Popup::open_id(ui.ctx(), popup);
            }
        }
    }

    let mut action = None;
    for ((rect, title, label, menu), response) in buttons.into_iter().zip(responses) {
        // Shown first, because a click on the title opens or closes it.
        dropdown_menu(&response, |ui| menu(ui, available, &mut action));
        let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));
        response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), open, label));
        let fill = if open { theme.accent } else { theme.panel };
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(RADIUS),
            theme.interactive(fill, &response),
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            title,
            font.clone(),
            theme.ink,
        );
    }
    action
}

type Menu = fn(&mut Ui, Available, &mut Option<MenuAction>);

/// Adds an entry, which is grayed out unless it is `enabled`.
fn entry(
    ui: &mut Ui,
    (icon, label, keys): (Icon, &str, &str),
    enabled: bool,
    value: MenuAction,
    action: &mut Option<MenuAction>,
) {
    let danger = value == MenuAction::Delete;
    let response = ui.add_enabled_ui(enabled, |ui| shortcut_item(ui, icon, label, keys, danger));
    if response.inner.clicked() {
        *action = Some(value);
    }
}

fn file_menu(ui: &mut Ui, available: Available, action: &mut Option<MenuAction>) {
    use MenuAction::*;
    let has_image = available.has_image;
    entry(ui, (Icon::File, "New", "Ctrl + N"), has_image, New, action);
    let open = (Icon::FolderOpen, "Open image", "Ctrl + O");
    entry(ui, open, true, OpenImage, action);
    menu_divider(ui);
    // Project files come after version 1.
    ui.add_enabled_ui(false, |ui| {
        shortcut_item(ui, Icon::FloppyDisk, "Save project", "Ctrl + S", false)
            .on_disabled_hover_text("Not available yet")
    });
    let export = (Icon::FileExport, "Export", "Ctrl + E");
    entry(ui, export, has_image, Export, action);
    menu_divider(ui);
    let exit = (Icon::RightFromBracket, "Exit", "Ctrl + Q");
    entry(ui, exit, true, Exit, action);
}

fn edit_menu(ui: &mut Ui, available: Available, action: &mut Option<MenuAction>) {
    use MenuAction::*;
    let selected = available.has_selection;
    let canvas_size = (Icon::Expand, "Canvas size", "");
    entry(ui, canvas_size, available.has_image, CanvasSize, action);
    menu_divider(ui);
    let undo = (Icon::RotateLeft, "Undo", "Ctrl + Z");
    entry(ui, undo, available.can_undo, Undo, action);
    let redo = (Icon::RotateRight, "Redo", "Ctrl + Y");
    entry(ui, redo, available.can_redo, Redo, action);
    menu_divider(ui);
    let cut = (Icon::Scissors, "Cut", "Ctrl + X");
    entry(ui, cut, selected, Cut, action);
    entry(ui, (Icon::Copy, "Copy", "Ctrl + C"), selected, Copy, action);
    entry(ui, (Icon::Paste, "Paste", "Ctrl + V"), true, Paste, action);
    menu_divider(ui);
    entry(ui, (Icon::Trash, "Delete", "Del"), selected, Delete, action);
}

fn help_menu(ui: &mut Ui, available: Available, action: &mut Option<MenuAction>) {
    use MenuAction::*;
    let shortcuts = (Icon::Keyboard, "Keyboard shortcuts", "");
    entry(ui, shortcuts, true, KeyboardShortcuts, action);
    menu_divider(ui);
    let updates = (Icon::Download, "Check for updates", "");
    let can_check = available.can_check_for_updates;
    entry(ui, updates, can_check, CheckForUpdates, action);
    entry(ui, (Icon::CircleInfo, "About", ""), true, About, action);
}
