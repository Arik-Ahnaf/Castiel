use eframe::egui::{
    Align2, Color32, FontId, Frame, Margin, Popup, Rect, Response, Role, Sense, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};

use super::{RADIUS, text_size};
use crate::icons::Icon;
use crate::theme::{Theme, shadow};

const ITEM_SIZE: Vec2 = vec2(148.0, 24.0);
const ITEM_RADIUS: u8 = 2;
const OPTION_INSET: f32 = 6.0;

pub(super) fn menu_frame(theme: Theme) -> Frame {
    Frame::new()
        .fill(theme.surface)
        .corner_radius(RADIUS)
        .inner_margin(Margin::same(6))
        .shadow(shadow([0, 4]))
}

/// Opens a menu when `response` is right-clicked. Clicking an item closes it.
pub fn context_menu(response: &Response, content: impl FnOnce(&mut Ui)) {
    let theme = Theme::of(&response.ctx);
    Popup::context_menu(response)
        .frame(menu_frame(theme))
        .width(ITEM_SIZE.x + 12.0)
        .show(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            content(ui);
        });
}

pub fn menu_item(ui: &mut Ui, icon: Icon, label: &str, danger: bool) -> Response {
    let theme = Theme::of(ui.ctx());
    let fill = if danger {
        theme.danger
    } else {
        Color32::TRANSPARENT
    };
    let (rect, response) = row(ui, label, ITEM_SIZE, 30.0, fill, false);
    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 15.0, rect.center().y), Vec2::splat(14.0));
    icon.paint(ui, icon_rect, theme.ink);
    response
}

pub fn menu_divider(ui: &mut Ui) {
    let theme = Theme::of(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ITEM_SIZE.x, 2.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, theme.panel);
}

/// The width an option needs to show its whole label.
pub(super) fn option_width(ui: &Ui, label: &str) -> f32 {
    let font = FontId::proportional(text_size::MEDIUM);
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    (text.size().x + 2.0 * OPTION_INSET).ceil()
}

/// One option in a dropdown's list.
pub(super) fn option_row(ui: &mut Ui, label: &str, selected: bool, width: f32) -> Response {
    let theme = Theme::of(ui.ctx());
    let fill = if selected {
        theme.accent
    } else {
        Color32::TRANSPARENT
    };
    row(
        ui,
        label,
        vec2(width, ITEM_SIZE.y),
        OPTION_INSET,
        fill,
        selected,
    )
    .1
}

fn row(
    ui: &mut Ui,
    label: &str,
    size: Vec2,
    text_inset: f32,
    fill: Color32,
    selected: bool,
) -> (Rect, Response) {
    let theme = Theme::of(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, label));
    let fill = if fill != Color32::TRANSPARENT {
        theme.interactive(fill, &response)
    } else if response.hovered() || response.has_focus() {
        theme.panel
    } else {
        fill
    };
    ui.painter().rect_filled(rect, ITEM_RADIUS, fill);
    ui.painter().with_clip_rect(rect).text(
        pos2(rect.left() + text_inset, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(text_size::MEDIUM),
        theme.ink,
    );
    (rect, response)
}
