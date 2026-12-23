//! Copying the finished image, and saving it as a file. Both work on their own thread.

use std::io::{Cursor, ErrorKind};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use arboard::{Clipboard, ImageData};
use eframe::egui::{
    Color32, Context, FontId, Rect, Ui, pos2,
    text::{LayoutJob, TextWrapping},
};
use image::codecs::jpeg::JpegEncoder;
use image::{ImageFormat, RgbImage};
use rfd::FileDialog;

use crate::components::text_size;
use crate::editor::{Document, OutputAction, Snapshot};
use crate::settings::{ExportFormat, SaveFolder, Settings};
use crate::theme::Theme;

const JPEG_QUALITY: u8 = 92;
/// How long a success message stays, in seconds.
const MESSAGE_TIME: f64 = 5.0;

/// `None` when the save dialog was canceled, otherwise the message to show.
type Outcome = Result<Option<String>, String>;

pub struct Exporter {
    sender: Sender<(OutputAction, Outcome)>,
    receiver: Receiver<(OutputAction, Outcome)>,
    /// The actions still going on. Each can run only once at a time.
    running: Vec<OutputAction>,
    message: Option<Message>,
}

struct Message {
    text: String,
    /// When to hide it, in egui's time. Errors stay until the next action.
    until: Option<f64>,
}

impl Default for Exporter {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Self {
            sender,
            receiver,
            running: Vec::new(),
            message: None,
        }
    }
}

impl Exporter {
    /// Starts copying or saving. `window` is the window the save dialog belongs to.
    pub fn start(
        &mut self,
        action: OutputAction,
        document: Option<&Document>,
        settings: &Settings,
        ctx: &Context,
        window: &eframe::Frame,
    ) {
        if self.running.contains(&action) {
            return;
        }
        let Some(document) = document else {
            self.message = Some(Message {
                text: "Add an image first".to_owned(),
                until: Some(ctx.input(|input| input.time) + MESSAGE_TIME),
            });
            return;
        };
        self.message = None;
        self.running.push(action);

        let snapshot = Snapshot::new(ctx, document);
        let job: Box<dyn FnOnce() -> Outcome + Send> = match action {
            OutputAction::Copy => Box::new(move || copy(&snapshot)),
            OutputAction::Export => {
                let format = settings.export_format;
                let dialog = save_dialog(folder(settings.save_folder), format).set_parent(window);
                Box::new(move || match dialog.save_file() {
                    Some(path) => save(&snapshot, path, format).map(Some),
                    None => Ok(None),
                })
            }
        };
        let sender = self.sender.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let outcome = catch_unwind(AssertUnwindSafe(job))
                .unwrap_or_else(|_| Err("Something went wrong while drawing the image".to_owned()));
            // This only fails when the app is closing.
            let _ = sender.send((action, outcome));
            ctx.request_repaint();
        });
    }

    /// Shows how it went, on one line in `rect`.
    pub fn show(&mut self, ui: &Ui, rect: Rect) {
        let now = ui.input(|input| input.time);
        while let Ok((action, outcome)) = self.receiver.try_recv() {
            self.running.retain(|running| *running != action);
            let (text, is_error) = match outcome {
                Ok(Some(text)) => (text, false),
                Ok(None) => continue,
                Err(text) => (text, true),
            };
            self.message = Some(Message {
                text,
                until: (!is_error).then_some(now + MESSAGE_TIME),
            });
        }
        if let Some(until) = self.message.as_ref().and_then(|message| message.until) {
            if now < until {
                ui.request_repaint_after(Duration::from_secs_f64(until - now));
            } else {
                self.message = None;
            }
        }

        let theme = Theme::of(ui.ctx());
        if let Some(message) = &self.message {
            paint_line(ui, rect, &message.text, theme.ink);
        } else if self.running.contains(&OutputAction::Copy) {
            paint_line(ui, rect, "Copying...", theme.ink);
        }
    }
}

/// Paints one line of text, shortened with "…" if it is wider than `rect`.
fn paint_line(ui: &Ui, rect: Rect, text: &str, color: Color32) {
    let font = FontId::proportional(text_size::MEDIUM);
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = TextWrapping::truncate_at_width(rect.width());
    let galley = ui.painter().layout_job(job);
    let top = rect.center().y - galley.size().y / 2.0;
    ui.painter().galley(pos2(rect.left(), top), galley, color);
}

fn copy(snapshot: &Snapshot) -> Outcome {
    let image = snapshot.render()?;
    let (width, height) = image.dimensions();
    let pixels = image::DynamicImage::ImageRgb8(image).into_rgba8();
    Clipboard::new()
        .and_then(|mut clipboard| {
            clipboard.set_image(ImageData {
                width: width as usize,
                height: height as usize,
                bytes: pixels.into_raw().into(),
            })
        })
        .map_err(|error| format!("Couldn't copy the image: {error}"))?;
    Ok(Some("Copied to the clipboard".to_owned()))
}

fn extensions(format: ExportFormat) -> &'static [&'static str] {
    match format {
        ExportFormat::Png => &["png"],
        ExportFormat::Jpg => &["jpg", "jpeg"],
        ExportFormat::Webp => &["webp"],
    }
}

/// Opens in `folder`, with `format` as the first choice.
fn save_dialog(folder: Option<PathBuf>, format: ExportFormat) -> FileDialog {
    let mut formats = [
        (ExportFormat::Png, "PNG image"),
        (ExportFormat::Jpg, "JPG image"),
        (ExportFormat::Webp, "WebP image"),
    ];
    // Sorting keeps the order of the others.
    formats.sort_by_key(|(other, _)| *other != format);
    let mut dialog = FileDialog::new().set_title("Export image");
    for (format, name) in formats {
        dialog = dialog.add_filter(name, extensions(format));
    }
    let name = free_name(folder.as_deref(), extensions(format)[0]);
    dialog = dialog.set_file_name(name);
    match folder {
        Some(folder) => dialog.set_directory(folder),
        None => dialog,
    }
}

/// The folder picked in the settings, or the home folder if the system has no such folder.
fn folder(folder: SaveFolder) -> Option<PathBuf> {
    match folder {
        SaveFolder::Pictures => dirs::picture_dir(),
        SaveFolder::Downloads => dirs::download_dir(),
        SaveFolder::Documents => dirs::document_dir(),
    }
    .filter(|path| path.is_dir())
    .or_else(dirs::home_dir)
}

/// "meme.png", or "meme 2.png" and so on if that file exists.
fn free_name(folder: Option<&Path>, extension: &str) -> String {
    let first = format!("meme.{extension}");
    let Some(folder) = folder else {
        return first;
    };
    std::iter::once(first.clone())
        .chain((2..1000).map(|number| format!("meme {number}.{extension}")))
        .find(|name| !folder.join(name).exists())
        .unwrap_or(first)
}

/// Saves in the format of the path's extension. Without a known one, adds the one of
/// `default`.
fn save(snapshot: &Snapshot, path: PathBuf, default: ExportFormat) -> Result<String, String> {
    let (path, format) = with_extension(path, default)?;
    let bytes = encode(&snapshot.render()?, format)?;
    let name = display_name(&path);
    write(&path, &bytes).map_err(|error| match error.kind() {
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
            format!("Couldn't save {name}: you can't write to this folder")
        }
        ErrorKind::StorageFull => format!("Couldn't save {name}: the disk is full"),
        _ => format!("Couldn't save {name}: {error}"),
    })?;
    Ok(match path.parent().and_then(Path::file_name) {
        Some(folder) => format!("Saved {name} in {}", folder.to_string_lossy()),
        None => format!("Saved {name}"),
    })
}

fn display_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

fn with_extension(path: PathBuf, default: ExportFormat) -> Result<(PathBuf, ExportFormat), String> {
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy());
    let known = [ExportFormat::Png, ExportFormat::Jpg, ExportFormat::Webp]
        .into_iter()
        .find(|format| {
            let extension = extension.as_deref().unwrap_or_default();
            let mut all = extensions(*format).iter();
            all.any(|other| other.eq_ignore_ascii_case(extension))
        });
    if let Some(format) = known {
        return Ok((path, format));
    }
    let mut full = path.into_os_string();
    full.push(".");
    full.push(extensions(default)[0]);
    let path = PathBuf::from(full);
    // The dialog only asked about replacing the name without the extension.
    if path.exists() {
        return Err(format!("{} already exists", display_name(&path)));
    }
    Ok((path, default))
}

fn encode(image: &RgbImage, format: ExportFormat) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    match format {
        ExportFormat::Png => image.write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png),
        ExportFormat::Webp => image.write_to(&mut Cursor::new(&mut bytes), ImageFormat::WebP),
        ExportFormat::Jpg => {
            image.write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY))
        }
    }
    .map_err(|error| format!("Couldn't create the image: {error}"))?;
    Ok(bytes)
}

/// Writes a new file first, so that a failure never damages a file that is being replaced.
fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(format!(".{}.tmp", std::process::id()));
    let temporary = PathBuf::from(temporary);
    let result = std::fs::write(&temporary, bytes).and_then(|()| std::fs::rename(&temporary, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> Snapshot {
        Snapshot::new(&Context::default(), &Document::demo())
    }

    /// An empty folder for one test.
    fn test_folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("castiel-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn every_format_is_saved_at_full_size() {
        let folder = test_folder("formats");
        for (name, format) in [
            ("a.png", ImageFormat::Png),
            ("b.JPG", ImageFormat::Jpeg),
            ("c.jpeg", ImageFormat::Jpeg),
            ("d.webp", ImageFormat::WebP),
        ] {
            let path = folder.join(name);
            save(&snapshot(), path.clone(), ExportFormat::Png).unwrap();
            let bytes = std::fs::read(path).unwrap();
            assert_eq!(image::guess_format(&bytes).unwrap(), format, "{name}");
            let image = image::load_from_memory(&bytes).unwrap();
            assert_eq!((image.width(), image.height()), (270, 300));
        }
        // No temporary files are left.
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 4);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_missing_extension_is_added_without_replacing_a_file() {
        let folder = test_folder("extension");
        let path = folder.join("my.meme");
        save(&snapshot(), path.clone(), ExportFormat::Webp).unwrap();
        let saved = std::fs::read(folder.join("my.meme.webp")).unwrap();
        let error = save(&snapshot(), path, ExportFormat::Webp).unwrap_err();
        assert_eq!(error, "my.meme.webp already exists");
        assert_eq!(std::fs::read(folder.join("my.meme.webp")).unwrap(), saved);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_suggested_name_is_not_taken() {
        let folder = test_folder("name");
        assert_eq!(free_name(Some(&folder), "png"), "meme.png");
        std::fs::write(folder.join("meme.png"), "").unwrap();
        assert_eq!(free_name(Some(&folder), "png"), "meme 2.png");
        assert_eq!(free_name(Some(&folder), "jpg"), "meme.jpg");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_read_only_folder_gives_an_error() {
        use std::os::unix::fs::PermissionsExt;
        let folder = test_folder("read-only");
        std::fs::set_permissions(&folder, PermissionsExt::from_mode(0o555)).unwrap();
        let error = save(&snapshot(), folder.join("a.png"), ExportFormat::Png).unwrap_err();
        assert!(error.contains("can't write to this folder"), "{error}");
        std::fs::set_permissions(&folder, PermissionsExt::from_mode(0o755)).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
    }
}
