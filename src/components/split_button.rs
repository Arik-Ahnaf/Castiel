use eframe::egui::{CornerRadius, Popup, RectAlign, Response, Ui};

use super::menu::menu_frame;
use super::{IconButton, RADIUS};
use crate::icons::Icon;
use crate::theme::Theme;

/// A toolbar button joined to an arrow, which opens a row of related buttons.
/// Clicking one of them closes the row. Returns the response of `main`.
pub fn split_button(
    ui: &mut Ui,
    main: IconButton,
    menu_label: &str,
    menu: impl FnOnce(&mut Ui),
) -> Response {
    let theme = Theme::of(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let left = CornerRadius {
            nw: RADIUS,
            sw: RADIUS,
            ..Default::default()
        };
        let right = CornerRadius {
            ne: RADIUS,
            se: RADIUS,
            ..Default::default()
        };
        let response = ui.add(main.corners(left));

        let popup_id = ui.next_auto_id().with("popup");
        let open = Popup::is_id_open(ui.ctx(), popup_id);
        let arrow = ui.add(
            IconButton::new(Icon::ArrowDown, menu_label)
                .selected(open)
                .width(16.0)
                .corners(right),
        );
        // Hangs from the toolbar's lower edge, in line with the arrow's right side.
        Popup::menu(&arrow)
            .id(popup_id)
            .frame(menu_frame(theme))
            .align(RectAlign::BOTTOM_END)
            .gap(8.0)
            .show(|ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    menu(ui);
                });
            });
        response
    })
    .inner
}
