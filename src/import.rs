//! Getting images into the editor: picked in a dialog, pasted, or dropped on the window.
//! Reading them happens on other threads.

use std::ffi::OsString;
use std::io::{BufRead, Seek};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use arboard::Clipboard;
use eframe::egui::{ColorImage, Context, Event, InputState, Key};
use image::{DynamicImage, ImageDecoder, ImageError, ImageReader};
use rfd::FileDialog;

use crate::editor::{Picture, PictureError, check_size};
use crate::message::MessageLine;

const EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];
const NOTHING_TO_PASTE: &str = "There's no image on the clipboard";

pub struct Importer {
    sender: Sender<Update>,
    receiver: Receiver<Update>,
    /// How many threads are reading images.
    reading: usize,
    picking: bool,
    paste_key: PasteKey,
}

/// What to add to the meme.
pub enum Imported {
    /// From a file.
    Image(Picture),
    /// From the clipboard.
    PastedImage(Picture),
    /// The clipboard has the text of the copied layer.
    CopiedLayer,
}

enum Update {
    Added(Imported),
    Failed(String),
    /// The dialog was closed, and this many files were picked.
    Picked(usize),
    Finished,
}

impl Default for Importer {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Self {
            sender,
            receiver,
            reading: 0,
            picking: false,
            paste_key: PasteKey::default(),
        }
    }
}

impl Importer {
    pub fn is_reading(&self) -> bool {
        self.reading > 0
    }

    /// Whether the dialog for picking images is open.
    pub fn is_picking(&self) -> bool {
        self.picking
    }

    /// Returns what is ready, in the order to add it.
    pub fn finished(&mut self, messages: &mut MessageLine) -> Vec<Imported> {
        let mut imported = Vec::new();
        while let Ok(update) = self.receiver.try_recv() {
            match update {
                Update::Added(item) => imported.push(item),
                Update::Failed(error) => messages.error(error),
                Update::Picked(count) => {
                    self.picking = false;
                    if count > 0 {
                        messages.clear();
                        self.reading += 1;
                    }
                }
                Update::Finished => self.reading -= 1,
            }
        }
        imported
    }

    /// Opens the system's dialog for picking images. `window` is the window it belongs to.
    pub fn pick(&mut self, ctx: &Context, window: &eframe::Frame) {
        if self.picking {
            return;
        }
        self.picking = true;
        let dialog = FileDialog::new()
            .set_title("Add an image")
            .add_filter("Images", &EXTENSIONS)
            .set_parent(window);
        let output = Output::new(self, ctx);
        std::thread::spawn(move || {
            let paths = dialog.pick_files().unwrap_or_default();
            output.send(Update::Picked(paths.len()));
            if !paths.is_empty() {
                output.run(|output| output.add_files(&paths));
            }
        });
    }

    /// Adds the files that were dropped on the window. Returns whether there were any.
    pub fn take_dropped_files(&mut self, ctx: &Context, messages: &mut MessageLine) -> bool {
        let paths: Vec<PathBuf> = ctx.input(|input| {
            let files = input.raw.dropped_files.iter();
            files.map(|file| file.path().to_owned()).collect()
        });
        if paths.is_empty() {
            return false;
        }
        self.read(ctx, messages, move |output| output.add_files(&paths));
        true
    }

    /// Adds what was pasted in this frame. While `typing`, pasted text belongs to the
    /// text field. `copied` is the text of the copied layer.
    pub fn handle_paste(
        &mut self,
        ctx: &Context,
        messages: &mut MessageLine,
        typing: bool,
        copied: Option<&str>,
    ) {
        match ctx.input(|input| self.paste_key.update(input)) {
            Some(Pasted::Image(image)) => {
                self.read(ctx, messages, move |output| output.add_pixels(image));
            }
            Some(Pasted::Text(text)) if !typing => {
                let copied = copied.map(str::to_owned);
                self.read(ctx, messages, move |output| {
                    output.add_text(&text, copied.as_deref());
                });
            }
            Some(Pasted::Other) if !typing => {
                self.read(ctx, messages, |output| output.add_clipboard());
            }
            _ => {}
        }
    }

    /// Does the same as the paste shortcut.
    pub fn paste(&mut self, ctx: &Context, messages: &mut MessageLine, copied: Option<&str>) {
        let copied = copied.map(str::to_owned);
        self.read(ctx, messages, move |output| {
            let text = Clipboard::new().and_then(|mut clipboard| clipboard.get_text());
            output.add_text(&text.unwrap_or_default(), copied.as_deref());
        });
    }

    fn read(
        &mut self,
        ctx: &Context,
        messages: &mut MessageLine,
        job: impl FnOnce(&Output) + Send + 'static,
    ) {
        messages.clear();
        self.reading += 1;
        let output = Output::new(self, ctx);
        std::thread::spawn(move || output.run(job));
    }
}

enum Pasted {
    Image(Arc<ColorImage>),
    Text(String),
    /// Something egui can't read, or nothing at all.
    Other,
}

/// Notices when the paste shortcut is pressed.
///
/// egui reports pasted text and images. For anything else, such as files copied in the
/// Windows file manager, it swallows the key press and only reports the release.
#[derive(Default)]
struct PasteKey {
    /// The key press was reported, so it wasn't the shortcut.
    pressed: bool,
    pasted: bool,
}

impl PasteKey {
    fn update(&mut self, input: &InputState) -> Option<Pasted> {
        let mut result = None;
        for event in &input.events {
            match event {
                Event::PasteImage(image) => {
                    self.pasted = true;
                    result = Some(Pasted::Image(image.clone()));
                }
                Event::Paste(text) => {
                    self.pasted = true;
                    result = Some(Pasted::Text(text.clone()));
                }
                Event::Key {
                    key: Key::V,
                    pressed: true,
                    ..
                } => self.pressed = true,
                Event::Key {
                    key: Key::V,
                    pressed: false,
                    ..
                } => {
                    if !self.pressed && !self.pasted {
                        result = Some(Pasted::Other);
                    }
                    *self = Self::default();
                }
                // The release goes to another window, or its press came from one.
                Event::WindowFocused(_) => {
                    self.pressed = false;
                    self.pasted = false;
                }
                _ => {}
            }
        }
        result
    }
}

/// Sends the results of a thread to the window.
struct Output {
    sender: Sender<Update>,
    ctx: Context,
}

impl Output {
    fn new(importer: &Importer, ctx: &Context) -> Self {
        Self {
            sender: importer.sender.clone(),
            ctx: ctx.clone(),
        }
    }

    fn send(&self, update: Update) {
        // This only fails when the app is closing.
        let _ = self.sender.send(update);
        self.ctx.request_repaint();
    }

    fn run(&self, job: impl FnOnce(&Self)) {
        if catch_unwind(AssertUnwindSafe(|| job(self))).is_err() {
            let error = "Something went wrong while reading the image";
            self.send(Update::Failed(error.to_owned()));
        }
        self.send(Update::Finished);
    }

    /// Adds every file that is an image, and reports the last one that isn't.
    fn add_files(&self, paths: &[PathBuf]) {
        for path in paths {
            self.send(match read_file(path) {
                Ok(picture) => Update::Added(Imported::Image(picture)),
                Err(problem) => {
                    let name = path.file_name().unwrap_or(path.as_os_str());
                    Update::Failed(format!("Couldn't add {}: {problem}", name.display()))
                }
            });
        }
    }

    fn add_pixels(&self, image: Arc<ColorImage>) {
        self.send(match Picture::new(image) {
            Ok(picture) => Update::Added(Imported::PastedImage(picture)),
            Err(error) => Update::Failed(format!("Couldn't paste: {}", describe(error))),
        });
    }

    /// Adds what a text on the clipboard stands for: a copied layer, or files.
    fn add_text(&self, text: &str, copied: Option<&str>) {
        let is_copied = |copied: &str| copied.lines().eq(text.lines());
        if !text.is_empty() && copied.is_some_and(is_copied) {
            return self.send(Update::Added(Imported::CopiedLayer));
        }
        let paths = paths_in(text);
        if paths.is_empty() {
            self.add_clipboard();
        } else {
            self.add_files(&paths);
        }
    }

    /// Looks for copied files and images. Browsers and some other apps offer a text along
    /// with an image, and egui only reports the text.
    fn add_clipboard(&self) {
        let Ok(mut clipboard) = Clipboard::new() else {
            return self.send(Update::Failed("Couldn't read the clipboard".to_owned()));
        };
        if let Ok(paths) = clipboard.get().file_list()
            && !paths.is_empty()
        {
            return self.add_files(&paths);
        }
        match clipboard.get_image() {
            Ok(image) => {
                let size = [image.width, image.height];
                let image = ColorImage::from_rgba_unmultiplied(size, &image.bytes);
                self.add_pixels(Arc::new(image));
            }
            Err(_) => self.send(Update::Failed(NOTHING_TO_PASTE.to_owned())),
        }
    }
}

/// The files in a text, if each line is a full path or a `file://` address. File managers
/// on Linux copy files as such a text.
fn paths_in(text: &str) -> Vec<PathBuf> {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let paths: Option<Vec<PathBuf>> = lines
        .map(|line| {
            let path = match line.strip_prefix("file://") {
                Some(address) => decode_percent(address),
                None => PathBuf::from(line.trim_matches('"')),
            };
            (path.is_absolute() && path.is_file()).then_some(path)
        })
        .collect();
    paths.unwrap_or_default()
}

/// Turns `%20` and the like in the path of a `file://` address into what they stand for.
fn decode_percent(address: &str) -> PathBuf {
    let mut bytes = Vec::new();
    let mut rest = address.as_bytes();
    while let [first, tail @ ..] = rest {
        let code = tail
            .get(..2)
            .and_then(|code| std::str::from_utf8(code).ok());
        let code = code.and_then(|code| u8::from_str_radix(code, 16).ok());
        match code.filter(|_| *first == b'%') {
            Some(byte) => {
                bytes.push(byte);
                rest = &tail[2..];
            }
            None => {
                bytes.push(*first);
                rest = tail;
            }
        }
    }
    #[cfg(unix)]
    let path: OsString = std::os::unix::ffi::OsStringExt::from_vec(bytes);
    #[cfg(not(unix))]
    let path: OsString = String::from_utf8_lossy(&bytes)
        .trim_start_matches('/')
        .to_owned()
        .into();
    PathBuf::from(path)
}

fn read_file(path: &Path) -> Result<Picture, String> {
    if !path.is_file() {
        return Err("it isn't a file".to_owned());
    }
    // The content decides about the format, and not the name.
    let reader = ImageReader::open(path).and_then(ImageReader::with_guessed_format);
    decode(reader.map_err(|error| error.to_string())?)
}

/// Turns the image the way its camera was held. Animations become their first frame.
fn decode<R: BufRead + Seek>(reader: ImageReader<R>) -> Result<Picture, String> {
    let explain = |error: ImageError| match error {
        ImageError::Unsupported(_) => "it isn't an image Castiel can open".to_owned(),
        ImageError::Limits(_) => describe(PictureError::TooLarge).to_owned(),
        ImageError::IoError(error) if error.kind() != std::io::ErrorKind::UnexpectedEof => {
            error.to_string()
        }
        _ => "the file is damaged".to_owned(),
    };
    let mut decoder = reader.into_decoder().map_err(explain)?;
    let (width, height) = decoder.dimensions();
    check_size(width as usize, height as usize).map_err(describe)?;
    let orientation = decoder.orientation().map_err(explain)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(explain)?;
    image.apply_orientation(orientation);

    let image = image.into_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let image = ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    Picture::new(Arc::new(image)).map_err(|error| describe(error).to_owned())
}

fn describe(error: PictureError) -> &'static str {
    match error {
        PictureError::Empty => "the image is empty",
        PictureError::TooLarge => "the image is too large",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Modifiers, RawInput, Vec2};
    use image::{ImageFormat, Rgba, RgbaImage};
    use std::io::Cursor;

    fn read(bytes: &[u8]) -> Result<Picture, String> {
        decode(
            ImageReader::new(Cursor::new(bytes))
                .with_guessed_format()
                .unwrap(),
        )
    }

    fn encoded(format: ImageFormat) -> Vec<u8> {
        let image = RgbaImage::from_pixel(40, 20, Rgba([200, 100, 50, 255]));
        let image = DynamicImage::ImageRgba8(image);
        let image = match format {
            ImageFormat::Jpeg => image.into_rgb8().into(),
            _ => image,
        };
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, format).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn every_format_can_be_read() {
        for format in [
            ImageFormat::Png,
            ImageFormat::Jpeg,
            ImageFormat::WebP,
            ImageFormat::Gif,
        ] {
            let picture = read(&encoded(format)).unwrap();
            assert_eq!(picture.size(), Vec2::new(40.0, 20.0), "{format:?}");
        }
    }

    #[test]
    fn photos_are_turned_upright() {
        let mut jpeg = encoded(ImageFormat::Jpeg);
        // An Exif block that says the camera was turned by 90 degrees.
        let exif = b"\xFF\xE1\x00\x22Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        jpeg.splice(2..2, exif.iter().copied());
        assert_eq!(read(&jpeg).unwrap().size(), Vec2::new(20.0, 40.0));
    }

    #[test]
    fn broken_and_huge_files_give_an_error() {
        let not_an_image = "it isn't an image Castiel can open";
        assert_eq!(read(b"hello").unwrap_err(), not_an_image);
        assert_eq!(read(b"").unwrap_err(), not_an_image);

        for format in [ImageFormat::Png, ImageFormat::WebP, ImageFormat::Gif] {
            let bytes = encoded(format);
            let error = read(&bytes[..bytes.len() / 2]).unwrap_err();
            assert_eq!(error, "the file is damaged", "{format:?}");
        }

        // A tiny file that claims to be 60000 pixels wide and high.
        let mut bomb = encoded(ImageFormat::Gif);
        bomb[6..10].copy_from_slice(&[0x60, 0xEA, 0x60, 0xEA]);
        assert_eq!(read(&bomb).unwrap_err(), "the image is too large");
    }

    #[test]
    fn copied_files_are_found_in_text() {
        let folder = std::env::temp_dir().join(format!("castiel-paste-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("100% cat.png");
        std::fs::write(&path, "").unwrap();
        let plain = path.to_str().unwrap().to_owned();
        assert_eq!(paths_in(&plain), std::slice::from_ref(&path));
        #[cfg(unix)]
        {
            let address = plain.replace('%', "%25").replace(' ', "%20");
            let text = format!("file://{address}\r\n{plain}\r\n");
            assert_eq!(paths_in(&text), [path.clone(), path.clone()]);
        }
        for text in ["", "hello", "cat.png", &format!("{plain}\nhello")] {
            assert!(paths_in(text).is_empty(), "{text:?}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_paste_that_egui_does_not_report_is_noticed() {
        let key = |pressed| Event::Key {
            key: Key::V,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        };
        let mut paste = PasteKey::default();
        let mut update = |events: Vec<Event>| {
            let input = RawInput {
                events,
                ..Default::default()
            };
            let mut result = None;
            let output = Context::default().run_ui(input, |ui| {
                result = ui.input(|input| paste.update(input));
            });
            output.drop_without_applying_deltas();
            result
        };
        // Typing the letter.
        assert!(update(vec![key(true)]).is_none());
        assert!(update(vec![key(false)]).is_none());
        // Pasting text, which is reported once.
        let pasted = update(vec![Event::Paste("a".to_owned())]);
        assert!(matches!(pasted, Some(Pasted::Text(_))));
        assert!(update(vec![key(false)]).is_none());
        // Pasting something else.
        assert!(matches!(update(vec![key(false)]), Some(Pasted::Other)));
    }
}
