use std::borrow::Cow;
use std::io::Cursor;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gpui::{AssetSource, Result, SharedString, TestAppContext};
use image::{Rgba, RgbaImage};
use rustc_hash::FxHashMap;

use super::item_art::{
    ItemArtCache, card_art_size, composite_flask_strip, decode_item_art, infer_item_cells,
};

fn png_bytes(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    let img = RgbaImage::from_pixel(width, height, Rgba(color));
    let mut buf = Cursor::new(Vec::new());
    let _ = img.write_to(&mut buf, image::ImageFormat::Png);
    buf.into_inner()
}

struct CountingAssets {
    files: FxHashMap<String, Vec<u8>>,
    loads: Arc<AtomicUsize>,
}

impl AssetSource for CountingAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        self.loads.fetch_add(1, Ordering::SeqCst);
        Ok(self.files.get(path).cloned().map(Cow::Owned))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

#[test]
fn infers_cells_and_card_sizes_across_poe2_and_poe1_grids() {
    assert_eq!(infer_item_cells(108, 108), Some((1, 1)));
    assert_eq!(infer_item_cells(212, 108), Some((2, 1)));
    assert_eq!(infer_item_cells(105, 212), Some((1, 2)));
    assert_eq!(infer_item_cells(212, 212), Some((2, 2)));
    assert_eq!(infer_item_cells(108, 316), Some((1, 3)));
    assert_eq!(infer_item_cells(212, 316), Some((2, 3)));
    assert_eq!(infer_item_cells(108, 420), Some((1, 4)));
    assert_eq!(infer_item_cells(212, 420), Some((2, 4)));
    // Mid-res (78px/cell) and PoE 1 (47px/cell) grids.
    assert_eq!(infer_item_cells(80, 80), Some((1, 1)));
    assert_eq!(infer_item_cells(156, 236), Some((2, 3)));
    assert_eq!(infer_item_cells(47, 47), Some((1, 1)));
    assert_eq!(infer_item_cells(94, 188), Some((2, 4)));
    // Outlier high-res textures fall back smoothly.
    assert_eq!(card_art_size(108, 108), (36.0, 36.0));
    assert_eq!(card_art_size(212, 316), (72.0, 108.0));
    assert_eq!(card_art_size(212, 420), (72.0, 144.0));
    assert_eq!(card_art_size(512, 512), (72.0, 72.0));
    assert_eq!(card_art_size(512, 1024), (72.0, 144.0));
}

#[test]
fn composites_three_panel_flask_strips_into_single_column() {
    let mut strip = RgbaImage::new(30, 20);
    // Panel 0 (front): transparent center, white rim at (0, 0)
    strip.put_pixel(0, 0, Rgba([255, 255, 255, 255]));
    // Panel 1 (back): dark blue at (5, 5)
    strip.put_pixel(15, 5, Rgba([0, 0, 100, 255]));
    // Panel 2 (liquid): solid red at (5, 5)
    strip.put_pixel(25, 5, Rgba([220, 0, 0, 255]));

    let composited = composite_flask_strip(&strip);
    assert_eq!(composited.dimensions(), (10, 20));
    assert_eq!(composited.get_pixel(0, 0).0, [255, 255, 255, 255]);
    assert_eq!(composited.get_pixel(5, 5).0, [220, 0, 0, 255]);

    let mut png = Cursor::new(Vec::new());
    let _ = strip.write_to(&mut png, image::ImageFormat::Png);
    let decoded = decode_item_art("poe2/items/Flasks/Basetypes/FlaskLife01.png", png.get_ref());
    assert_eq!(decoded.map(|art| (art.width, art.height)), Some((10, 20)));
}

#[gpui::test]
fn cache_loads_lazily_reuses_decoded_images_and_evicts_lru(cx: &mut TestAppContext) {
    let loads = Arc::new(AtomicUsize::new(0));
    let assets = CountingAssets {
        files: FxHashMap::from_iter([
            (
                "poe2/items/Rings/RingA.png".to_owned(),
                png_bytes(108, 108, [255, 0, 0, 255]),
            ),
            (
                "poe2/items/Rings/RingB.png".to_owned(),
                png_bytes(108, 108, [0, 255, 0, 255]),
            ),
            (
                "poe2/items/Rings/RingC.png".to_owned(),
                png_bytes(108, 108, [0, 0, 255, 255]),
            ),
        ]),
        loads: Arc::clone(&loads),
    };
    let cache = cx.update(|cx| ItemArtCache::with_source(2, Arc::new(assets), cx));
    let ring_a = SharedString::from("poe2/items/Rings/RingA.png");
    let ring_b = SharedString::from("poe2/items/Rings/RingB.png");
    let ring_c = SharedString::from("poe2/items/Rings/RingC.png");
    let missing = SharedString::from("poe2/items/Rings/Missing.png");

    let get = |path: &SharedString, cx: &mut TestAppContext| {
        cache.update(cx, |cache, cx| cache.get_or_load(path, None, cx))
    };

    // Nothing loaded until requested.
    assert_eq!(loads.load(Ordering::SeqCst), 0);
    assert!(cache.read_with(cx, |cache, _| cache.is_empty()));

    // First request is non-blocking (returns None) and kicks off one background load.
    assert!(get(&ring_a, cx).is_none());
    cx.run_until_parked();
    assert_eq!(loads.load(Ordering::SeqCst), 1);

    // Second request hits the cache immediately without touching the asset source again.
    let first = get(&ring_a, cx);
    let second = get(&ring_a, cx);
    assert!(first.is_some());
    assert!(second.is_some());
    if let (Some(first), Some(second)) = (first, second) {
        assert!(Arc::ptr_eq(&first.image, &second.image));
        assert_eq!((first.width, first.height), (108, 108));
    }
    assert_eq!(loads.load(Ordering::SeqCst), 1);

    // Missing art resolves to None and negatively caches without retrying disk.
    assert!(get(&missing, cx).is_none());
    cx.run_until_parked();
    assert_eq!(loads.load(Ordering::SeqCst), 2);
    assert!(cache.read_with(cx, |cache, _| cache.is_missing(&missing)));
    assert!(get(&missing, cx).is_none());
    cx.run_until_parked();
    assert_eq!(loads.load(Ordering::SeqCst), 2);

    // Loading RingB and RingC exceeds capacity (2) and evicts the least recently used entry.
    let _ = get(&ring_a, cx);
    let _ = get(&ring_b, cx);
    cx.run_until_parked();
    // Touch ring_a so ring_b becomes LRU, then load ring_c.
    assert!(get(&ring_a, cx).is_some());
    let _ = get(&ring_c, cx);
    cx.run_until_parked();

    cache.read_with(cx, |cache, _| {
        assert_eq!(cache.len(), 2);
        assert!(cache.is_ready(&ring_a));
        assert!(cache.is_ready(&ring_c));
        assert!(!cache.is_ready(&ring_b));
    });
}
