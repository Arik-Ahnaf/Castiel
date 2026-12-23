//! The dialog that offers a new version.

use std::time::Duration;

use eframe::egui::{
    Align2, Color32, Context, FontId, Frame, Id, Label, Modal, Rect, RichText, Role, ScrollArea,
    Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, WidgetText, pos2, vec2,
};
use semver::Version;

use super::{Offer, Step};
use crate::components::{BORDER, Button, RADIUS, checkbox, text_size};
use crate::icons::Icon;
use crate::theme::{Theme, shadow};

const WIDTH: f32 = 280.0;
const PADDING: f32 = 20.0;
const GAP: f32 = 16.0;
/// Notes that need more height than this can be scrolled.
const MAX_NOTES_HEIGHT: f32 = 120.0;

pub enum Choice {
    Cancel,
    Update,
}

pub fn show(
    ctx: &Context,
    current: &Version,
    offer: &mut Offer,
    can_install: bool,
) -> Option<Choice> {
    let theme = Theme::of(ctx);
    let response = Modal::new(Id::unique("update"))
        .backdrop_color(theme.overlay())
        .frame(Frame::new())
        .show(ctx, |ui| content(ui, theme, current, offer, can_install));
    // A click beside the dialog doesn't close it, because that is easily done by accident.
    let escape = !response.backdrop_response.clicked() && response.should_close();
    if escape && !matches!(offer.step, Step::Installing) {
        return Some(Choice::Cancel);
    }
    response.inner
}

fn content(
    ui: &mut Ui,
    theme: Theme,
    current: &Version,
    offer: &mut Offer,
    can_install: bool,
) -> Option<Choice> {
    let width = WIDTH - 2.0 * PADDING;
    // The height depends on these texts, so lay them out first.
    let notes: Vec<_> = offer
        .release
        .notes
        .iter()
        .map(|note| layout(ui, note, width - 24.0))
        .collect();
    let notes_height = notes.iter().map(|note| note.1 + 6.6).sum::<f32>() - 6.6;
    let visible_height = notes_height.min(MAX_NOTES_HEIGHT);
    let status = match &offer.step {
        Step::Ready(_) => Some("Installing closes Castiel. Cancel to export your meme first."),
        Step::Installing => Some("Installing..."),
        Step::Failed(error) => Some(error.as_str()),
        Step::Ask | Step::Downloading(_) => None,
    };
    let status = status.map(|text| layout(ui, text, width));
    let status_height = status.as_ref().map_or(18.0, |status| status.1.max(18.0));

    let notes_box = if notes.is_empty() {
        0.0
    } else {
        42.0 + visible_height + GAP
    };
    let height = 95.4 + notes_box + status_height + GAP + Button::SIZE.y + PADDING;
    let (rect, response) = ui.allocate_exact_size(vec2(WIDTH, height), Sense::hover());
    let title = format!("Update available: {}", offer.release.version);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &title));
    ui.painter().add(shadow([0, 4]).as_shape(rect, RADIUS));
    ui.painter().rect_filled(rect, RADIUS, theme.surface);

    let center = rect.center().x;
    let title = pos2(center, rect.top() + 25.7);
    text(
        ui,
        title,
        Align2::CENTER_CENTER,
        "Update available",
        text_size::BIG,
    );
    let line = Rect::from_min_size(pos2(center - 85.0, rect.top() + 37.4), vec2(170.0, 2.0));
    ui.painter().rect_filled(line, 0, theme.accent);
    versions(
        ui,
        theme,
        pos2(center, rect.top() + 67.4),
        current,
        &offer.release.version,
    );

    let left = rect.left() + PADDING;
    let mut top = rect.top() + 95.4;
    if !notes.is_empty() {
        let area = Rect::from_min_size(pos2(left, top), vec2(width, 42.0 + visible_height));
        ui.painter().rect_filled(area, RADIUS, theme.panel);
        let heading = area.min + vec2(12.0, 17.7);
        text(
            ui,
            heading,
            Align2::LEFT_CENTER,
            "What's new",
            text_size::BIG,
        );
        let list = Rect::from_min_size(
            area.min + vec2(12.0, 31.7),
            vec2(width - 16.0, visible_height),
        );
        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 6.6);
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for (label, _) in notes {
                    ui.set_max_width(width - 24.0);
                    ui.add(label);
                }
            });
        });
        top += notes_box;
    }

    let row = Rect::from_min_size(pos2(left, top), vec2(width, status_height));
    ui.scope_builder(UiBuilder::new().max_rect(row), |ui| {
        if let Some((label, _)) = status {
            ui.add(label);
        } else if let Step::Downloading(progress) = &offer.step {
            let size = offer.release.package.as_ref().map_or(0, |it| it.size);
            progress_bar(ui, theme, row, progress.fraction(size));
            ui.request_repaint_after(Duration::from_millis(100));
        } else {
            checkbox(ui, &mut offer.skip, "Skip this version");
        }
    });

    let update = match &offer.step {
        Step::Ask | Step::Downloading(_) => {
            if can_install {
                "Update"
            } else {
                // Opens the release's page.
                "Download"
            }
        }
        Step::Ready(_) | Step::Installing => "Install",
        Step::Failed(_) => "Retry",
    };
    let button = vec2(115.0, Button::SIZE.y);
    let cancel_rect = Rect::from_min_size(pos2(left, row.bottom() + GAP), button);
    let update_rect = cancel_rect.translate(vec2(button.x + 10.0, 0.0));
    let cancel = Button::new("Cancel").width(button.x).outlined();
    let update = Button::new(update).width(button.x);
    let mut choice = None;
    ui.add_enabled_ui(!matches!(offer.step, Step::Installing), |ui| {
        if ui.put(cancel_rect, cancel).clicked() {
            choice = Some(Choice::Cancel);
        }
        ui.add_enabled_ui(!matches!(offer.step, Step::Downloading(_)), |ui| {
            if ui.put(update_rect, update).clicked() {
                choice = Some(Choice::Update);
            }
        });
    });
    choice
}

/// A label that wraps at `width`, and its height.
fn layout(ui: &Ui, text: &str, width: f32) -> (Label, f32) {
    let font = FontId::proportional(text_size::MEDIUM);
    let galley = ui
        .painter()
        .layout(text.to_owned(), font.clone(), Color32::PLACEHOLDER, width);
    let height = galley.size().y;
    let label = Label::new(WidgetText::from(RichText::new(text).font(font)));
    (label.wrap().selectable(false), height)
}

fn text(ui: &Ui, pos: eframe::egui::Pos2, anchor: Align2, text: &str, size: f32) {
    let ink = Theme::of(ui.ctx()).ink;
    ui.painter()
        .text(pos, anchor, text, FontId::proportional(size), ink);
}

/// The current version, an arrow and the new version.
fn versions(ui: &Ui, theme: Theme, center: eframe::egui::Pos2, current: &Version, new: &Version) {
    let font = FontId::proportional(text_size::MEDIUM);
    let galleys = [current, new].map(|version| {
        ui.painter()
            .layout_no_wrap(format!("v{version}"), font.clone(), theme.ink)
    });
    let width = galleys
        .iter()
        .fold(60.0_f32, |width, galley| width.max(galley.size().x + 16.0));
    let offset = vec2(17.0 + width / 2.0, 0.0);
    for (galley, center, fill) in [
        (&galleys[0], center - offset, theme.panel),
        (&galleys[1], center + offset, theme.accent),
    ] {
        let rect = Rect::from_center_size(center, vec2(width, 24.0));
        ui.painter().rect_filled(rect, RADIUS, fill);
        let pos = rect.center() - galley.size() / 2.0;
        ui.painter().galley(pos, galley.clone(), theme.ink);
    }
    let arrow = Rect::from_center_size(center, Vec2::splat(14.0));
    Icon::RightLong.paint(ui, arrow, theme.ink);
}

fn progress_bar(ui: &Ui, theme: Theme, rect: Rect, fraction: f32) {
    ui.painter().rect_filled(rect, RADIUS, theme.panel);
    let mut done = rect;
    done.set_width(rect.width() * fraction);
    ui.painter().rect_filled(done, RADIUS, theme.accent);
    let stroke = Stroke::new(BORDER, theme.ink);
    ui.painter()
        .rect_stroke(rect, RADIUS, stroke, StrokeKind::Inside);
    let percent = format!("{:.0}%", fraction * 100.0);
    text(
        ui,
        rect.center(),
        Align2::CENTER_CENTER,
        &percent,
        text_size::MEDIUM,
    );
}
