//! The line at the bottom of the window that says how things went.

use std::time::Duration;

use eframe::egui::{
    Context, FontId, Rect, Ui, pos2,
    text::{LayoutJob, TextWrapping},
};

use crate::components::text_size;
use crate::theme::Theme;

/// How long a message that isn't an error stays, in seconds.
const MESSAGE_TIME: f64 = 5.0;

/// The latest message.
#[derive(Default)]
pub struct MessageLine(Option<Message>);

struct Message {
    text: String,
    /// When to hide it, in egui's time. Errors stay until the next action.
    until: Option<f64>,
}

impl MessageLine {
    pub fn info(&mut self, ctx: &Context, text: impl Into<String>) {
        self.0 = Some(Message {
            text: text.into(),
            until: Some(ctx.input(|input| input.time) + MESSAGE_TIME),
        });
    }

    pub fn error(&mut self, text: String) {
        self.0 = Some(Message { text, until: None });
    }

    pub fn clear(&mut self) {
        self.0 = None;
    }

    /// Shows the message in `rect`, or `busy` if there is none. Shortens it with "…" if
    /// it is too wide.
    pub fn show(&mut self, ui: &Ui, rect: Rect, busy: Option<&str>) {
        let now = ui.input(|input| input.time);
        if let Some(until) = self.0.as_ref().and_then(|message| message.until) {
            if now < until {
                ui.request_repaint_after(Duration::from_secs_f64(until - now));
            } else {
                self.0 = None;
            }
        }
        let message = self.0.as_ref().map(|message| message.text.as_str());
        let Some(text) = message.or(busy) else {
            return;
        };

        let color = Theme::of(ui.ctx()).ink;
        let font = FontId::proportional(text_size::MEDIUM);
        let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
        job.wrap = TextWrapping::truncate_at_width(rect.width());
        let galley = ui.painter().layout_job(job);
        let top = rect.center().y - galley.size().y / 2.0;
        ui.painter().galley(pos2(rect.left(), top), galley, color);
    }
}
