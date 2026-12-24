//! The pixels of an image layer, and the textures made from them.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use eframe::egui::{ColorImage, Context, Id, TextureHandle, TextureOptions, Vec2};
use image::RgbaImage;

/// The largest width or height an image can have.
pub const MAX_SIDE: usize = 16 * 1024;
/// The most pixels an image can have, which take up 400 MB.
pub const MAX_PIXELS: usize = 100_000_000;
/// The longest side of the smallest copy.
const SMALLEST_SIDE: usize = 32;

/// An image that was added by the user. Never changes, so layers and threads can share it.
///
/// Holds a single frame. Animations would need one list of copies for each frame.
pub struct Picture {
    id: u64,
    /// The full image, then copies that are each half as large as the one before. Images
    /// shown much smaller than they are would flicker and look jagged without them, and
    /// a graphics card may not take the full image.
    levels: Vec<Arc<ColorImage>>,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Picture({}, {:?})", self.id, self.levels[0].resolution())
    }
}

/// Two pictures are only equal if they are the same one, which avoids comparing pixels.
impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Picture {
    /// Takes a while for large images, so call it on another thread.
    pub fn new(image: Arc<ColorImage>) -> Result<Self, PictureError> {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);

        check_size(image.width(), image.height())?;
        let mut levels = vec![image];
        loop {
            let last = &levels[levels.len() - 1];
            let [width, height] = last.resolution();
            if width.max(height) <= SMALLEST_SIDE {
                break;
            }
            let half = halve(last);
            levels.push(Arc::new(half));
        }
        Ok(Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            levels,
        })
    }

    pub fn size(&self) -> Vec2 {
        let [width, height] = self.levels[0].resolution();
        Vec2::new(width as f32, height as f32)
    }

    /// The full image.
    pub fn image(&self) -> &ColorImage {
        &self.levels[0]
    }

    /// Whether the other picture shows the same. Copying transparent pixels to the clipboard
    /// and back may change them a little.
    pub fn looks_like(&self, other: &Self) -> bool {
        let (image, other) = (self.image(), other.image());
        let mut pixels = image.pixels().iter().zip(other.pixels());
        image.resolution() == other.resolution()
            && pixels.all(|(a, b)| {
                let channels = a.to_array().into_iter().zip(b.to_array());
                channels.into_iter().all(|(a, b)| a.abs_diff(b) <= 2)
            })
    }

    /// The smallest copy that is at least `shown` physical pixels large and fits in a texture.
    fn level_for(&self, shown: Vec2, max_side: usize) -> usize {
        let fits = |level: &ColorImage| level.width().max(level.height()) <= max_side;
        let first = self.levels.iter().position(|level| fits(level));
        let first = first.unwrap_or(self.levels.len() - 1);
        let is_enough = |level: &ColorImage| {
            level.width() as f32 >= shown.x.floor() && level.height() as f32 >= shown.y.floor()
        };
        let last = self.levels.iter().rposition(|level| is_enough(level));
        last.unwrap_or(0).max(first)
    }

    /// The texture to show the picture with, at `shown` physical pixels.
    pub fn texture(self: &Arc<Self>, ctx: &Context, shown: Vec2) -> TextureHandle {
        let max_side = ctx.input(|input| input.max_texture_side);
        let level = self.level_for(shown, max_side);
        let cache = ctx.data_mut(|data| {
            data.get_temp_mut_or_default::<TextureCache>(Id::unique("picture-textures"))
                .clone()
        });
        let mut cache = cache.0.lock().unwrap_or_else(PoisonError::into_inner);
        // Free the textures of pictures that are no longer on any layer.
        cache.retain(|_, (picture, _)| picture.strong_count() > 0);
        let (_, texture) = cache.entry((self.id, level)).or_insert_with(|| {
            let name = format!("picture-{}-{level}", self.id);
            let texture =
                ctx.load_texture(name, self.levels[level].clone(), TextureOptions::LINEAR);
            (Arc::downgrade(self), texture)
        });
        texture.clone()
    }
}

/// The textures by picture and level.
type Textures = HashMap<(u64, usize), (Weak<Picture>, TextureHandle)>;

#[derive(Clone, Default)]
struct TextureCache(Arc<Mutex<Textures>>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureError {
    Empty,
    TooLarge,
}

pub fn check_size(width: usize, height: usize) -> Result<(), PictureError> {
    if width == 0 || height == 0 {
        Err(PictureError::Empty)
    } else if width.max(height) > MAX_SIDE || width * height > MAX_PIXELS {
        Err(PictureError::TooLarge)
    } else {
        Ok(())
    }
}

/// Averages the premultiplied colors, so that transparent pixels don't bleed into others.
fn halve(image: &ColorImage) -> ColorImage {
    let [width, height] = image.resolution();
    let bytes = image.pixels().iter().flat_map(|pixel| pixel.to_array());
    let full = RgbaImage::from_raw(width as u32, height as u32, bytes.collect())
        .expect("there are four bytes for each pixel");
    let [width, height] = [width.div_ceil(2), height.div_ceil(2)];
    let half = image::imageops::thumbnail(&full, width as u32, height as u32);
    ColorImage::from_rgba_premultiplied([width, height], half.as_raw())
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;

    fn picture(width: usize, height: usize) -> Picture {
        let image = ColorImage::filled([width, height], Color32::RED);
        Picture::new(Arc::new(image)).unwrap()
    }

    #[test]
    fn smaller_copies_are_used_when_shown_small_or_too_large_for_a_texture() {
        let picture = picture(1001, 500);
        let sizes: Vec<_> = picture.levels.iter().map(|l| l.resolution()).collect();
        assert_eq!(sizes[..3], [[1001, 500], [501, 250], [251, 125]]);
        assert_eq!(sizes.last(), Some(&[32, 16]));
        assert!(picture.levels.iter().all(|l| l.pixels()[0] == Color32::RED));

        assert_eq!(picture.level_for(Vec2::new(1001.0, 500.0), 2048), 0);
        assert_eq!(picture.level_for(Vec2::new(4000.0, 2000.0), 2048), 0);
        assert_eq!(picture.level_for(Vec2::new(300.0, 150.0), 2048), 1);
        assert_eq!(picture.level_for(Vec2::new(2.0, 1.0), 2048), 5);
        assert_eq!(picture.level_for(Vec2::new(1001.0, 500.0), 256), 2);
    }

    #[test]
    fn textures_are_reused_and_freed() {
        let ctx = Context::default();
        let picture = Arc::new(picture(64, 64));
        let shown = Vec2::splat(64.0);
        let id = picture.texture(&ctx, shown).id();
        assert_eq!(picture.texture(&ctx, shown).id(), id);
        let count = || ctx.tex_manager().read().num_allocated();
        let before = count();
        drop(picture);
        let other = Arc::new(self::picture(64, 64));
        let _ = other.texture(&ctx, shown);
        assert_eq!(count(), before);
    }

    #[test]
    fn impossible_sizes_are_refused() {
        assert_eq!(check_size(0, 5), Err(PictureError::Empty));
        assert_eq!(check_size(MAX_SIDE + 1, 1), Err(PictureError::TooLarge));
        assert_eq!(check_size(16_000, 16_000), Err(PictureError::TooLarge));
        assert_eq!(check_size(8000, 6000), Ok(()));
    }
}
