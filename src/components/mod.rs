//! Reusable widgets, drawn to match the components in the design.

mod button;
mod checkbox;
mod color_button;
mod color_picker;
mod dropdown;
mod icon_button;
mod layer_row;
mod menu;
mod panel;
mod section;
mod segmented;
mod shortcut_recorder;
mod split_button;
mod text_input;
mod toggle;
mod value_field;

pub use button::Button;
pub use checkbox::checkbox;
pub use color_button::color_button;
pub use dropdown::Dropdown;
pub use icon_button::{Glyph, IconButton};
pub use layer_row::{LayerRow, LayerRowResponse};
pub use menu::{context_menu, menu_divider, menu_item};
pub use panel::{Side, dashed_box, docked_panel};
pub use section::{labeled, labeled_toggle, section_header};
pub use segmented::segmented;
pub use shortcut_recorder::shortcut_recorder;
pub use split_button::split_button;
pub use text_input::secret_input;
pub use toggle::toggle;
pub use value_field::ValueField;

/// Text sizes from the design.
pub mod text_size {
    pub const MEDIUM: f32 = 12.0;
    pub const BIG: f32 = 16.0;
    pub const HUGE: f32 = 24.0;
}

/// Corner radius of nearly everything in the design.
pub const RADIUS: u8 = 4;
/// Border width of fields.
pub const BORDER: f32 = 2.0;
