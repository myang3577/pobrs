//! The images of the tree art as pixmaps, their smaller copies, and the cut parts that draws
//! read.

use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use super::path::side;
use pob_session::assets::RgbaImage;
use pob_tree_model::art::{ImageId, PixelRect, Tint};
use rustc_hash::FxHashMap;
use tiny_skia::{FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};

/// The smallest copy is 1/64 of the image. The art of a `PoE` 2 orbit is up to 1333 pixels wide,
/// and draws a few pixels wide when the tree is zoomed out.
const MAX_LEVEL: usize = 6;
/// Maximum byte size of cached cut/tinted sprite parts.
const DEFAULT_PART_CACHE_BYTES: usize = 64 * 1024 * 1024;

/// An image and its copies at 1/2, 1/4, ... of its size. Drawing a large image a few pixels
/// wide from the image itself skips most of its pixels and flickers.
#[derive(Debug)]
struct MipChain {
    levels: Vec<Arc<Pixmap>>,
}

impl MipChain {
    fn new(full: Pixmap) -> Self {
        let mut levels = vec![Arc::new(full)];
        while levels.len() <= MAX_LEVEL {
            let Some(next) = levels.last().and_then(|level| halve(level)) else {
                break;
            };
            levels.push(Arc::new(next));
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

/// A tint as the bytes that change the pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct TintKey {
    factors: [u8; 3],
    recolor: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PartKey {
    image: ImageId,
    level: usize,
    rect: [u32; 4],
    tint: Option<TintKey>,
}

#[derive(Debug)]
struct CacheEntry {
    part: Part,
    bytes: usize,
    tick: u64,
}

/// Byte-bounded LRU cache for cut or tinted sprite parts.
#[derive(Debug)]
struct PartCache {
    entries: FxHashMap<PartKey, CacheEntry>,
    bytes: usize,
    max_bytes: usize,
    tick: u64,
}

impl PartCache {
    fn new(max_bytes: usize) -> Self {
        Self {
            entries: FxHashMap::default(),
            bytes: 0,
            max_bytes,
            tick: 0,
        }
    }

    fn get(&mut self, key: &PartKey) -> Option<Part> {
        let entry = self.entries.get_mut(key)?;
        self.tick += 1;
        entry.tick = self.tick;
        Some(entry.part.clone())
    }

    fn get_or_insert(&mut self, key: PartKey, part: Part) -> Part {
        if let Some(existing) = self.get(&key) {
            return existing;
        }
        let entry_bytes = part.pixmap.data().len();
        if entry_bytes > self.max_bytes {
            return part;
        }
        if self.bytes.saturating_add(entry_bytes) > self.max_bytes {
            self.evict_until(self.max_bytes - entry_bytes);
        }
        self.tick += 1;
        self.bytes += entry_bytes;
        self.entries.insert(
            key,
            CacheEntry {
                part: part.clone(),
                bytes: entry_bytes,
                tick: self.tick,
            },
        );
        part
    }

    fn evict_until(&mut self, limit: usize) {
        let mut by_age: Vec<(u64, PartKey)> = self
            .entries
            .iter()
            .map(|(&key, entry)| (entry.tick, key))
            .collect();
        by_age.sort_unstable_by_key(|&(tick, _)| tick);
        for (_, key) in by_age {
            if self.bytes <= limit {
                break;
            }
            if let Some(removed) = self.entries.remove(&key) {
                self.bytes = self.bytes.saturating_sub(removed.bytes);
            }
        }
    }
}

/// Decodes the image of an [`ImageId`] to RGBA pixels. `None` when it fails.
pub(crate) type Decode = dyn Fn(ImageId) -> Option<RgbaImage> + Send + Sync;

/// The images of the tree art, by [`ImageId`], and the parts cut from them so far. An image
/// decodes when a draw first reads it: a tree version has large images, such as the
/// backgrounds of every ascendancy, that a build never shows.
pub(crate) struct ArtPixmaps {
    images: Vec<OnceLock<Option<MipChain>>>,
    decode: Box<Decode>,
    parts: Mutex<PartCache>,
}

impl std::fmt::Debug for ArtPixmaps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ArtPixmaps")
            .field("images", &self.images.len())
            .field("decoded", &self.decoded())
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
        Self::with_part_cache_limit(count, DEFAULT_PART_CACHE_BYTES, decode)
    }

    fn with_part_cache_limit(
        count: usize,
        max_bytes: usize,
        decode: impl Fn(ImageId) -> Option<RgbaImage> + Send + Sync + 'static,
    ) -> Self {
        Self {
            images: (0..count).map(|_| OnceLock::new()).collect(),
            decode: Box::new(decode),
            parts: Mutex::new(PartCache::new(max_bytes)),
        }
    }

    fn chain(&self, id: ImageId) -> Option<&MipChain> {
        self.images
            .get(id.index())?
            .get_or_init(|| (self.decode)(id).and_then(premultiplied).map(MipChain::new))
            .as_ref()
    }

    /// Decodes the image `id`, unless it has decoded. A draw that reads the image while it
    /// decodes waits for this decode.
    pub(crate) fn decode(&self, id: ImageId) {
        let _ = self.chain(id);
    }

    /// Whether the image `id` has decoded, or failed to.
    pub(crate) fn is_decoded(&self, id: ImageId) -> bool {
        self.images
            .get(id.index())
            .is_some_and(|image| image.get().is_some())
    }

    /// The number of images that have decoded, or failed to.
    pub(crate) fn decoded(&self) -> usize {
        self.images
            .iter()
            .filter(|image| image.get().is_some())
            .count()
    }

    /// The pixel size of the image `id`, once it has loaded.
    pub(crate) fn full_size(&self, id: ImageId) -> Option<(f32, f32)> {
        let full = self.chain(id)?.levels.first()?;
        Some((side(full.width()), side(full.height())))
    }

    fn level_arc(
        &self,
        id: ImageId,
        shrink: f32,
    ) -> Option<(&Arc<Pixmap>, &Arc<Pixmap>, usize, f32)> {
        let chain = self.chain(id)?;
        let level = level_for(shrink).min(chain.levels.len() - 1);
        let full = &chain.levels[0];
        let pixmap = &chain.levels[level];
        let share = side(pixmap.width()) / side(full.width());
        Some((full, pixmap, level, share))
    }

    /// The copy of the whole image `id` for a draw that shrinks it `shrink` times, its level,
    /// and the share of the image size that the copy has.
    pub(crate) fn level(&self, id: ImageId, shrink: f32) -> Option<(&Pixmap, usize, f32)> {
        let (_, pixmap, level, share) = self.level_arc(id, shrink)?;
        Some((pixmap.as_ref(), level, share))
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
        let (full, pixmap, level, share) = self.level_arc(id, shrink)?;
        let full_image = is_full_rect(full, source);
        let scaled = if full_image {
            tiny_skia::Rect::from_xywh(0.0, 0.0, side(pixmap.width()), side(pixmap.height()))?
        } else {
            scale_rect(source, share)?
        };
        if tint.is_none() && (full_image || is_full_rect(pixmap, scaled)) {
            return Some(Part {
                pixmap: Arc::clone(pixmap),
            });
        }
        let key = PartKey {
            image: id,
            level,
            rect: [scaled.x(), scaled.y(), scaled.width(), scaled.height()].map(f32::to_bits),
            tint: tint.map(tint_key),
        };
        {
            let mut parts = self.parts.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(part) = parts.get(&key) {
                return Some(part);
            }
        }
        let mut cut = cut_part(pixmap, scaled)?;
        if let Some(tint) = tint {
            apply_tint(&mut cut, tint);
        }
        let part = Part {
            pixmap: Arc::new(cut),
        };
        let mut parts = self.parts.lock().unwrap_or_else(PoisonError::into_inner);
        Some(parts.get_or_insert(key, part))
    }
}

fn is_full_rect(pixmap: &Pixmap, rect: tiny_skia::Rect) -> bool {
    rect.x() == 0.0
        && rect.y() == 0.0
        && rect.width().to_bits() == side(pixmap.width()).to_bits()
        && rect.height().to_bits() == side(pixmap.height()).to_bits()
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
fn tint_key(tint: Tint) -> TintKey {
    let color = tint.multiplier();
    TintKey {
        factors: [color.r, color.g, color.b]
            .map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8),
        recolor: matches!(tint, Tint::Recolor(_)),
    }
}

/// Multiplies each color channel by the tint, as upstream `SetDrawColor`. A recolor first makes
/// the pixel gray, halfway from its largest channel to white. The alpha stays, so premultiplied
/// channels multiply the same way, and their white is the alpha.
fn apply_tint(pixmap: &mut Pixmap, tint: Tint) {
    let TintKey { factors, recolor } = tint_key(tint);
    let factors = factors.map(u32::from);
    for pixel in pixmap.data_mut().as_chunks_mut::<4>().0 {
        if recolor {
            let largest = pixel[0].max(pixel[1]).max(pixel[2]);
            let light = largest.midpoint(pixel[3]);
            pixel[..3].fill(light);
        }
        for (channel, factor) in pixel[..3].iter_mut().zip(factors) {
            *channel = u8::try_from((u32::from(*channel) * factor + 127) / 255).unwrap_or(u8::MAX);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, PoisonError};

    use pob_session::assets::RgbaImage;
    use pob_tree_model::art::{PixelRect, Tint};
    use pob_tree_model::color::Rgba;

    use super::{ArtPixmaps, level_for};

    fn image_id(art: &pob_tree_model::art::TreeArt) -> Option<pob_tree_model::art::ImageId> {
        art.images().next().map(|(id, _)| id)
    }

    fn white_pixmaps(width: u32, height: u32, max_bytes: usize) -> ArtPixmaps {
        ArtPixmaps::with_part_cache_limit(1, max_bytes, move |_| {
            Some(RgbaImage {
                width,
                height,
                pixels: vec![255; (width * height * 4) as usize],
            })
        })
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
        let pixmaps = white_pixmaps(4, 4, 1024);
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

    #[test]
    fn shares_full_untinted_images_without_copying_or_caching()
    -> Result<(), Box<dyn std::error::Error>> {
        let art = crate::tabs::tree::test_support::one_image_art()?;
        let id = image_id(&art).ok_or("no image")?;
        let pixmaps = white_pixmaps(6, 4, 1024);
        let full = PixelRect {
            x: 0.0,
            y: 0.0,
            width: 6.0,
            height: 4.0,
        };
        let level0 = pixmaps.part(id, full, (6.0, 4.0), None).ok_or("no part")?;
        let level0_again = pixmaps.part(id, full, (6.0, 4.0), None).ok_or("no part")?;
        assert!(Arc::ptr_eq(&level0.pixmap, &level0_again.pixmap));
        // Even at a downsampled mip level with odd dimensions, the shared mip is returned.
        let level1 = pixmaps.part(id, full, (3.0, 2.0), None).ok_or("no part")?;
        let (_, mip1, _, _) = pixmaps.level_arc(id, 2.0).ok_or("no mip")?;
        assert!(Arc::ptr_eq(&level1.pixmap, mip1));
        let cache = pixmaps.parts.lock().unwrap_or_else(PoisonError::into_inner);
        assert_eq!(cache.bytes, 0);
        assert!(cache.entries.is_empty());
        Ok(())
    }

    #[test]
    fn evicts_least_recently_used_parts_at_the_byte_limit() -> Result<(), Box<dyn std::error::Error>>
    {
        let art = crate::tabs::tree::test_support::one_image_art()?;
        let id = image_id(&art).ok_or("no image")?;
        // Each 2x2 part is 16 bytes; capacity 32 bytes holds two parts.
        let pixmaps = white_pixmaps(8, 8, 32);
        let rect = |x: f64| PixelRect {
            x,
            y: 0.0,
            width: 2.0,
            height: 2.0,
        };
        let a = pixmaps.part(id, rect(0.0), (2.0, 2.0), None).ok_or("a")?;
        let b = pixmaps.part(id, rect(2.0), (2.0, 2.0), None).ok_or("b")?;
        // Touch `a` so `b` becomes least recently used.
        let a_hit = pixmaps.part(id, rect(0.0), (2.0, 2.0), None).ok_or("a2")?;
        assert!(Arc::ptr_eq(&a.pixmap, &a_hit.pixmap));
        // Inserting `c` evicts `b` while keeping `a` and `c`.
        let c = pixmaps.part(id, rect(4.0), (2.0, 2.0), None).ok_or("c")?;
        let a_still = pixmaps.part(id, rect(0.0), (2.0, 2.0), None).ok_or("a3")?;
        assert!(Arc::ptr_eq(&a.pixmap, &a_still.pixmap));
        let c_still = pixmaps.part(id, rect(4.0), (2.0, 2.0), None).ok_or("c2")?;
        assert!(Arc::ptr_eq(&c.pixmap, &c_still.pixmap));
        let b_miss = pixmaps.part(id, rect(2.0), (2.0, 2.0), None).ok_or("b2")?;
        assert!(!Arc::ptr_eq(&b.pixmap, &b_miss.pixmap));
        // A part larger than max_bytes still succeeds without breaking the byte cap.
        let large = PixelRect {
            x: 0.0,
            y: 0.0,
            width: 4.0,
            height: 4.0,
        };
        assert!(pixmaps.part(id, large, (4.0, 4.0), None).is_some());
        let cache = pixmaps.parts.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(cache.bytes <= cache.max_bytes);
        Ok(())
    }
}
