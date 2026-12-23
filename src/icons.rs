//! The icons from the design, embedded as SVG and tinted when painted.

use eframe::egui::{Color32, Image, Rect, Ui};

macro_rules! icons {
    ($($name:ident => $file:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Icon { $($name),* }

        impl Icon {
            fn image(self) -> Image<'static> {
                match self {
                    $(Self::$name => Image::from_bytes(
                        concat!("bytes://icons/", $file, ".svg"),
                        include_bytes!(concat!("../assets/icons/", $file, ".svg")),
                    )),*
                }
            }
        }
    };
}

icons! {
    ArrowDown => "arrow-down",
    ArrowPointer => "arrow-pointer",
    Bold => "bold",
    Check => "check",
    Crop => "crop",
    Display => "display",
    Duplicate => "duplicate",
    Eye => "eye",
    Fill => "fill",
    Gauge => "gauge",
    Gear => "gear",
    ICursor => "i-cursor",
    Image => "image",
    Italic => "italic",
    LayerAlignBottom => "layer-align-bottom",
    LayerAlignCenter => "layer-align-center",
    LayerAlignLeft => "layer-align-left",
    LayerAlignMiddle => "layer-align-middle",
    LayerAlignRight => "layer-align-right",
    LayerAlignTop => "layer-align-top",
    Layers => "layers",
    Lock => "lock",
    Opacity => "opacity",
    Pen => "pen",
    PenRuler => "pen-ruler",
    PushBackward => "push-backward",
    PushForward => "push-forward",
    PushToBack => "push-to-back",
    PushToFront => "push-to-front",
    Resize => "resize",
    RightLong => "right-long",
    Sliders => "sliders",
    Tag => "tag",
    Text => "text",
    TextAlignCenter => "text-align-center",
    TextAlignJustify => "text-align-justify",
    TextAlignLeft => "text-align-left",
    TextAlignRight => "text-align-right",
    Trash => "trash",
}

impl Icon {
    pub fn paint(self, ui: &Ui, rect: Rect, color: Color32) {
        self.image()
            .tint(color)
            .fit_to_exact_size(rect.size())
            .paint_at(ui, rect);
    }
}
