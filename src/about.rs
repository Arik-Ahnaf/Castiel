//! The About window.

use eframe::egui::{
    Align2, Color32, CursorIcon, FontId, Image, OpenUrl, Pos2, Rect, Role, Sense, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};

use crate::components::{RADIUS, text_size};
use crate::icons::Icon;
use crate::theme::Theme;
use crate::window::EscapeKey;

const LINKS: [(Icon, &str, &str); 2] = [
    (
        Icon::SquareXTwitter,
        "@ArikAhnaf1",
        "https://x.com/ArikAhnaf1",
    ),
    (
        Icon::Github,
        "Arik-Ahnaf/Castiel",
        "https://github.com/Arik-Ahnaf/Castiel",
    ),
];
const CREDIT: [&str; 2] = [
    "Made with care by Eric in figcraft",
    "and vibe coded with Opus.",
];

#[derive(Default)]
pub struct AboutWindow {
    escape: EscapeKey,
}

impl AboutWindow {
    pub const SIZE: Vec2 = vec2(300.0, 360.0);

    /// Shows the window's content. Returns whether Esc closed the window.
    pub fn show(&mut self, ui: &mut Ui) -> bool {
        let escape = self.escape.pressed(ui.ctx());
        let window = ui.max_rect();
        let theme = Theme::of(ui.ctx());
        ui.painter().rect_filled(window, 0, theme.window);

        let center = window.center().x;
        let logo =
            Rect::from_min_size(pos2(center - 56.0, window.top() + 24.0), Vec2::splat(112.0));
        ui.painter().rect_filled(logo, 10.5, theme.panel);
        Image::from_bytes(
            "bytes://icons/logo.svg",
            include_bytes!("../assets/icons/logo.svg"),
        )
        .fit_to_exact_size(logo.size())
        .paint_at(ui, logo);

        let text = |ui: &Ui, y: f32, text: &str, size: f32, color: Color32| {
            let pos = pos2(center, window.top() + y);
            let font = FontId::proportional(size);
            ui.painter()
                .text(pos, Align2::CENTER_CENTER, text, font, color);
        };
        text(ui, 158.6, "Castiel", text_size::HUGE, theme.ink);
        let version = Rect::from_center_size(pos2(center, window.top() + 193.0), vec2(60.0, 24.0));
        ui.painter().rect_filled(version, RADIUS, theme.panel);
        let number = concat!("v", env!("CARGO_PKG_VERSION"));
        text(ui, 193.0, number, text_size::MEDIUM, theme.ink);

        for (index, (icon, label, url)) in LINKS.into_iter().enumerate() {
            let top = window.top() + 219.0 + 38.0 * index as f32;
            link(ui, pos2(window.left() + 24.0, top), icon, label, url);
        }

        let faint = theme.ink.gamma_multiply(0.6);
        for (index, line) in CREDIT.into_iter().enumerate() {
            let y = 311.0 + 16.0 * index as f32;
            text(ui, y, line, text_size::MEDIUM, faint);
        }

        self.escape.update(ui.ctx());
        escape
    }
}

/// A row that opens a page in the browser.
fn link(ui: &Ui, corner: Pos2, icon: Icon, label: &str, url: &str) {
    let theme = Theme::of(ui.ctx());
    let rect = Rect::from_min_size(corner, vec2(252.0, 32.0));
    let response = ui
        .interact(rect, ui.scope_id().with(url), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::labeled(Role::Link, ui.is_enabled(), label));
    if response.clicked() {
        ui.ctx().open_url(OpenUrl::new_tab(url));
    }
    let fill = theme.interactive(theme.panel, &response);
    ui.painter().rect_filled(rect, RADIUS, fill);
    let center = pos2(rect.left() + 22.0, rect.center().y);
    icon.paint(
        ui,
        Rect::from_center_size(center, Vec2::splat(20.0)),
        theme.ink,
    );
    ui.painter().text(
        pos2(rect.left() + 42.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(text_size::MEDIUM),
        theme.ink,
    );
}
