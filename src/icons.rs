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
    Circle => "circle",
    CircleInfo => "circle-info",
    Copy => "copy",
    Crop => "crop",
    Display => "display",
    Download => "download",
    Duplicate => "duplicate",
    Expand => "expand",
    Eye => "eye",
    File => "file",
    FileExport => "file-export",
    Fill => "fill",
    FloppyDisk => "floppy-disk",
    FolderOpen => "folder-open",
    Gauge => "gauge",
    Gear => "gear",
    Github => "github",
    ICursor => "i-cursor",
    Image => "image",
    Italic => "italic",
    Keyboard => "keyboard",
    LayerAlignBottom => "layer-align-bottom",
    LayerAlignCenter => "layer-align-center",
    LayerAlignLeft => "layer-align-left",
    LayerAlignMiddle => "layer-align-middle",
    LayerAlignRight => "layer-align-right",
    LayerAlignTop => "layer-align-top",
    Layers => "layers",
    Link => "link",
    LinkSlash => "link-slash",
    Lock => "lock",
    Opacity => "opacity",
    Paste => "paste",
    Pen => "pen",
    PenRuler => "pen-ruler",
    PushBackward => "push-backward",
    PushForward => "push-forward",
    PushToBack => "push-to-back",
    PushToFront => "push-to-front",
    Resize => "resize",
    RightFromBracket => "right-from-bracket",
    RightLong => "right-long",
    RotateLeft => "rotate-left",
    RotateRight => "rotate-right",
    Scissors => "scissors",
    Shapes => "shapes",
    Sliders => "sliders",
    Square => "square",
    SquareXTwitter => "square-x-twitter",
    Star => "star",
    Tag => "tag",
    Text => "text",
    TextAlignCenter => "text-align-center",
    TextAlignJustify => "text-align-justify",
    TextAlignLeft => "text-align-left",
    TextAlignRight => "text-align-right",
    Thumbtack => "thumbtack",
    Trash => "trash",
    Triangle => "triangle",
}

impl Icon {
    pub fn paint(self, ui: &Ui, rect: Rect, color: Color32) {
        self.image()
            .tint(color)
            .fit_to_exact_size(rect.size())
            .paint_at(ui, rect);
    }
}
