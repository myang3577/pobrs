//! The images of the tree art as pixmaps, their smaller copies, and the cut parts that draws
//! read.

use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use super::path::side;
use pob_tree_model::art::{ImageId, PixelRect, Tint};
use pob_workbench::assets::RgbaImage;
use rustc_hash::FxHashMap;
use tiny_skia::{FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};

/// The smallest copy is 1/64 of the image. The art of a `PoE` 2 orbit is up to 1333 pixels wide,
/// and draws a few pixels wide when the tree is zoomed out.
const MAX_LEVEL: usize = 6;

/// An image and its copies at 1/2, 1/4, ... of its size. Drawing a large image a few pixels
/// wide from the image itself skips most of its pixels and flickers.
#[derive(Debug)]
struct MipChain {
    levels: Vec<Pixmap>,
}

impl MipChain {
    fn new(full: Pixmap) -> Self {
        let mut levels = vec![full];
        while levels.len() <= MAX_LEVEL {
            let Some(next) = levels.last().and_then(halve) else {
                break;
            };
            levels.push(next);
        }
        Self { levels }
    }
}

/// The copy of `source` at half its size: each pixel is the mean of 2 by 2 pixels.
fn halve(source: &Pixmap) -> Option<Pixmap> {
    let (width, height) = (source.width(), source.height());
    if width < 2 && height < 2 {
        return None;
    }
    let (half_w, half_h) = (width.div_ceil(2), height.div_ceil(2));
    let mut out = Pixmap::new(half_w, half_h)?;
    let data = source.data();
    let row = width as usize * 4;
    let pixel =
        |x: u32, y: u32| (y.min(height - 1) as usize) * row + (x.min(width - 1) as usize) * 4;
    let target = out.data_mut();
    for y in 0..half_h {
        for x in 0..half_w {
            let corners = [
                pixel(x * 2, y * 2),
                pixel(x * 2 + 1, y * 2),
                pixel(x * 2, y * 2 + 1),
                pixel(x * 2 + 1, y * 2 + 1),
            ];
            let at = (y * half_w + x) as usize * 4;
            for channel in 0..4 {
                let sum: u32 = corners.iter().map(|&c| u32::from(data[c + channel])).sum();
                target[at + channel] = u8::try_from((sum + 2) / 4).unwrap_or(u8::MAX);
            }
        }
    }
    Some(out)
}

/// `image` as a pixmap: tiny-skia keeps premultiplied alpha.
fn premultiplied(image: RgbaImage) -> Option<Pixmap> {
    let size = IntSize::from_wh(image.width, image.height)?;
    let mut pixels = image.pixels;
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        for channel in &mut pixel[..3] {
            *channel = u8::try_from((u32::from(*channel) * alpha + 127) / 255).unwrap_or(u8::MAX);
        }
    }
    Pixmap::from_vec(pixels, size)
}

/// A part of an image, cut from the copy that a draw reads, and tinted. The whole pixmap is
/// the part.
#[derive(Debug, Clone)]
pub(crate) struct Part {
    /// The cut pixels.
    pub(crate) pixmap: Arc<Pixmap>,
}

impl Part {
    /// The whole pixmap, in its pixels.
    pub(crate) fn rect(&self) -> Option<tiny_skia::Rect> {
        tiny_skia::Rect::from_xywh(
            0.0,
            0.0,
            side(self.pixmap.width()),
            side(self.pixmap.height()),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PartKey {
    image: ImageId,
    level: usize,
    rect: [u32; 4],
    tint: Option<[u8; 3]>,
}

/// Decodes the image of an [`ImageId`] to RGBA pixels. `None` when it fails.
pub(crate) type Decode = dyn Fn(ImageId) -> Option<RgbaImage> + Send + Sync;

/// The images of the tree art, by [`ImageId`], and the parts cut from them so far. An image
/// decodes when a draw first reads it: a tree version has large images, such as the
/// backgrounds of every ascendancy, that a build never shows.
pub(crate) struct ArtPixmaps {
    images: Vec<OnceLock<Option<MipChain>>>,
    decode: Box<Decode>,
    parts: Mutex<FxHashMap<PartKey, Part>>,
}

impl std::fmt::Debug for ArtPixmaps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let decoded = self
            .images
            .iter()
            .filter(|image| image.get().is_some())
            .count();
        f.debug_struct("ArtPixmaps")
            .field("images", &self.images.len())
            .field("decoded", &decoded)
            .finish_non_exhaustive()
    }
}

impl Default for ArtPixmaps {
    fn default() -> Self {
        Self::new(0, |_| None)
    }
}

impl ArtPixmaps {
    /// The `count` images that `decode` decodes on first use.
    pub(crate) fn new(
        count: usize,
        decode: impl Fn(ImageId) -> Option<RgbaImage> + Send + Sync + 'static,
    ) -> Self {
        Self {
            images: (0..count).map(|_| OnceLock::new()).collect(),
            decode: Box::new(decode),
            parts: Mutex::default(),
        }
    }

    fn chain(&self, id: ImageId) -> Option<&MipChain> {
        self.images
            .get(id.index())?
            .get_or_init(|| (self.decode)(id).and_then(premultiplied).map(MipChain::new))
            .as_ref()
    }

    /// The pixel size of the image `id`, once it has loaded.
    pub(crate) fn full_size(&self, id: ImageId) -> Option<(f32, f32)> {
        let full = self.chain(id)?.levels.first()?;
        Some((side(full.width()), side(full.height())))
    }

    /// The copy of the whole image `id` for a draw that shrinks it `shrink` times, its level,
    /// and the share of the image size that the copy has.
    pub(crate) fn level(&self, id: ImageId, shrink: f32) -> Option<(&Pixmap, usize, f32)> {
        let chain = self.chain(id)?;
        let level = level_for(shrink).min(chain.levels.len() - 1);
        let pixmap = &chain.levels[level];
        let share = side(pixmap.width()) / side(chain.levels[0].width());
        Some((pixmap, level, share))
    }

    /// The part `source` of `id` for a draw `device` pixels large, tinted with `tint`.
    pub(crate) fn part(
        &self,
        id: ImageId,
        source: PixelRect,
        device: (f32, f32),
        tint: Option<Tint>,
    ) -> Option<Part> {
        let source = rect_f32(source)?;
        let shrink = (source.width() / device.0.abs().max(1.0))
            .min(source.height() / device.1.abs().max(1.0));
        let (pixmap, level, share) = self.level(id, shrink)?;
        let scaled = scale_rect(source, share)?;
        let key = PartKey {
            image: id,
            level,
            rect: [scaled.x(), scaled.y(), scaled.width(), scaled.height()].map(f32::to_bits),
            tint: tint.map(tint_key),
        };
        let mut parts = self.parts.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(part) = parts.get(&key) {
            return Some(part.clone());
        }
        let mut cut = cut_part(pixmap, scaled)?;
        if let Some(tint) = tint {
            apply_tint(&mut cut, tint);
        }
        let part = Part {
            pixmap: Arc::new(cut),
        };
        parts.insert(key, part.clone());
        Some(part)
    }
}

/// The part `rect` of `pixmap` alone. A part of a smaller copy has fractional edges; it
/// resamples to whole pixels, so that a repeat of the cut repeats the part.
fn cut_part(pixmap: &Pixmap, rect: tiny_skia::Rect) -> Option<Pixmap> {
    let whole = |value: f32| value.fract() == 0.0;
    if whole(rect.x()) && whole(rect.y()) && whole(rect.width()) && whole(rect.height()) {
        return pixmap.clone_rect(rect.round()?);
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a part of an image is a small positive size"
    )]
    let (width, height) = (
        rect.width().round().max(1.0) as u32,
        rect.height().round().max(1.0) as u32,
    );
    let mut cut = Pixmap::new(width, height)?;
    let (sx, sy) = (side(width) / rect.width(), side(height) / rect.height());
    let transform = Transform::from_row(sx, 0.0, 0.0, sy, -rect.x() * sx, -rect.y() * sy);
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };
    cut.draw_pixmap(0, 0, pixmap.as_ref(), &paint, transform, None);
    Some(cut)
}

/// The copy level whose pixels are still at least as many as the device pixels of the draw.
fn level_for(shrink: f32) -> usize {
    if shrink.is_nan() || shrink < 2.0 {
        return 0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the level is a small positive whole number"
    )]
    let level = shrink.log2().floor() as usize;
    level.min(MAX_LEVEL)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "sprite rects are small whole pixel numbers"
)]
fn rect_f32(rect: PixelRect) -> Option<tiny_skia::Rect> {
    tiny_skia::Rect::from_xywh(
        rect.x as f32,
        rect.y as f32,
        rect.width as f32,
        rect.height as f32,
    )
}

fn scale_rect(rect: tiny_skia::Rect, share: f32) -> Option<tiny_skia::Rect> {
    tiny_skia::Rect::from_xywh(
        rect.x() * share,
        rect.y() * share,
        rect.width() * share,
        rect.height() * share,
    )
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the channels are clamped to 0..=255"
)]
fn tint_key(tint: Tint) -> [u8; 3] {
    let color = tint.multiplier();
    [color.r, color.g, color.b].map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Multiplies each color channel by the tint, as upstream `SetDrawColor`. The alpha stays, so
/// premultiplied channels multiply the same way.
fn apply_tint(pixmap: &mut Pixmap, tint: Tint) {
    let factors = tint_key(tint).map(u32::from);
    for pixel in pixmap.data_mut().as_chunks_mut::<4>().0 {
        for (channel, factor) in pixel[..3].iter_mut().zip(factors) {
            *channel = u8::try_from((u32::from(*channel) * factor + 127) / 255).unwrap_or(u8::MAX);
        }
    }
}

#[cfg(test)]
mod tests {
    use pob_tree_model::art::{PixelRect, Tint};
    use pob_tree_model::color::Rgba;
    use pob_workbench::assets::RgbaImage;

    use super::{ArtPixmaps, level_for};

    fn image_id(art: &pob_tree_model::art::TreeArt) -> Option<pob_tree_model::art::ImageId> {
        art.images().next().map(|(id, _)| id)
    }

    #[test]
    fn picks_the_copy_that_keeps_a_pixel_per_device_pixel() {
        assert_eq!(level_for(1.0), 0);
        assert_eq!(level_for(1.99), 0);
        assert_eq!(level_for(2.0), 1);
        assert_eq!(level_for(5.0), 2);
        assert_eq!(level_for(1e6), 6);
        assert_eq!(level_for(f32::NAN), 0);
    }

    #[test]
    fn tints_a_cut_part_by_multiplying_its_channels() -> Result<(), Box<dyn std::error::Error>> {
        let art = crate::tabs::tree::test_support::one_image_art()?;
        let id = image_id(&art).ok_or("no image")?;
        let pixmaps = ArtPixmaps::new(1, |_| {
            Some(RgbaImage {
                width: 4,
                height: 4,
                pixels: vec![255; 64],
            })
        });
        let source = PixelRect {
            x: 1.0,
            y: 1.0,
            width: 2.0,
            height: 2.0,
        };
        let tint = Tint::Color(Rgba::rgb(0x80, 0x00, 0xff));
        let part = pixmaps
            .part(id, source, (2.0, 2.0), Some(tint))
            .ok_or("no part")?;
        assert_eq!((part.pixmap.width(), part.pixmap.height()), (2, 2));
        assert_eq!(&part.pixmap.data()[..4], &[0x80, 0x00, 0xff, 0xff]);
        Ok(())
    }
}
