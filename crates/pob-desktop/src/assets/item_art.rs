//! Lazy asynchronous decoding and bounded LRU caching of 2D item art images.
//!
//! Item art is never decoded on the UI thread and missing art renders nothing (no placeholder
//! box). Decoded images are shared across item lists, equipment slots, databases, and item cards.

use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext, AssetSource, Entity, EntityId, Global, ImageCache,
    ImageCacheError, IntoElement, ObjectFit, RenderImage, Resource, SharedString, Styled,
    StyledImage, Task, WeakEntity, Window, img, px,
};
use image::{Frame, RgbaImage};
use pob_core::Game;
use pob_session::BuildSession;
use rustc_hash::FxHashMap;

use super::asset_path;

/// Maximum number of decoded item art images retained in memory.
pub const DEFAULT_CACHE_CAPACITY: usize = 512;

/// Logical pixels per inventory cell on an item card.
const CARD_CELL_PX: f32 = 36.0;

/// Known game-file pixel grids `(cell_step, border_padding)` used by `PoE` 2 and `PoE` 1 art.
const CELL_GRIDS: [(f32, f32); 3] = [(104.0, 4.0), (78.0, 0.0), (47.0, 0.0)];

/// A decoded item art image ready for GPU upload, with its logical pixel dimensions.
#[derive(Clone)]
pub struct DecodedItemArt {
    /// Decoded BGRA image for GPUI rendering.
    pub image: Arc<RenderImage>,
    /// Width in pixels (after compositing 3-panel flask strips).
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

enum EntryState {
    Loading {
        waiters: Vec<EntityId>,
        _task: Task<()>,
    },
    Ready(DecodedItemArt),
    Missing,
}

struct CacheEntry {
    state: EntryState,
    last_used: u64,
}

/// Process-wide lazy cache of decoded 2D item art.
pub struct ItemArtCache {
    capacity: usize,
    clock: u64,
    source: Arc<dyn AssetSource>,
    self_weak: WeakEntity<Self>,
    entries: FxHashMap<SharedString, CacheEntry>,
}

struct GlobalItemArtCache(Entity<ItemArtCache>);

impl Global for GlobalItemArtCache {}

/// Returns the process-wide [`ItemArtCache`], creating it lazily on first use.
pub fn item_art_cache(cx: &mut App) -> Entity<ItemArtCache> {
    if let Some(global) = cx.try_global::<GlobalItemArtCache>() {
        return global.0.clone();
    }
    let cache = ItemArtCache::new(cx);
    cx.set_global(GlobalItemArtCache(cache.clone()));
    cache
}

impl ItemArtCache {
    /// Creates an item art cache with [`DEFAULT_CACHE_CAPACITY`].
    pub fn new(cx: &mut App) -> Entity<Self> {
        Self::with_capacity(DEFAULT_CACHE_CAPACITY, cx)
    }

    /// Creates an item art cache bounded to `capacity` settled entries using `cx`'s asset source.
    pub fn with_capacity(capacity: usize, cx: &mut App) -> Entity<Self> {
        let source = cx.asset_source().clone();
        Self::with_source(capacity, source, cx)
    }

    /// Creates an item art cache backed by an explicit [`AssetSource`].
    pub fn with_source(
        capacity: usize,
        source: Arc<dyn AssetSource>,
        cx: &mut App,
    ) -> Entity<Self> {
        let entity = cx.new(|cx| Self {
            capacity: capacity.max(1),
            clock: 0,
            source,
            self_weak: cx.weak_entity(),
            entries: FxHashMap::default(),
        });
        cx.observe_release(&entity, |cache, cx| {
            cache.drop_all(cx);
        })
        .detach();
        entity
    }

    /// Returns the cached decoded image for `path` if ready, or starts a background load and
    /// returns `None` without blocking the frame. `waiter` is notified when a new image finishes
    /// decoding.
    pub fn get_or_load(
        &mut self,
        path: &SharedString,
        waiter: Option<EntityId>,
        cx: &mut App,
    ) -> Option<DecodedItemArt> {
        self.clock = self.clock.wrapping_add(1);
        let tick = self.clock;
        if let Some(entry) = self.entries.get_mut(path) {
            entry.last_used = tick;
            return match &mut entry.state {
                EntryState::Ready(art) => Some(art.clone()),
                EntryState::Missing => None,
                EntryState::Loading { waiters, .. } => {
                    if let Some(id) = waiter
                        && !waiters.contains(&id)
                    {
                        waiters.push(id);
                    }
                    None
                }
            };
        }

        let asset_source = Arc::clone(&self.source);
        let key = path.clone();
        let weak = self.self_weak.clone();
        let task = cx.spawn(async move |cx| {
            let decoded = cx
                .background_executor()
                .spawn({
                    let key = key.clone();
                    async move {
                        let bytes = asset_source.load(&key).ok().flatten()?;
                        decode_item_art(&key, &bytes)
                    }
                })
                .await;
            let _ = weak.update(cx, |cache, cx| {
                cache.finish_load(&key, decoded, cx);
            });
        });
        let waiters = waiter.into_iter().collect();
        self.entries.insert(
            path.clone(),
            CacheEntry {
                state: EntryState::Loading {
                    waiters,
                    _task: task,
                },
                last_used: tick,
            },
        );
        None
    }

    fn finish_load(&mut self, key: &SharedString, decoded: Option<DecodedItemArt>, cx: &mut App) {
        let Some(entry) = self.entries.get_mut(key) else {
            if let Some(art) = decoded {
                cx.drop_image(art.image, None);
            }
            return;
        };
        let has_image = decoded.is_some();
        let next_state = decoded.map_or(EntryState::Missing, EntryState::Ready);
        let previous = std::mem::replace(&mut entry.state, next_state);
        self.evict_lru(key, cx);
        if has_image && let EntryState::Loading { waiters, .. } = previous {
            for waiter in waiters {
                cx.notify(waiter);
            }
        }
    }

    fn evict_lru(&mut self, keep: &SharedString, cx: &mut App) {
        while self.entries.len() > self.capacity {
            let victim = self
                .entries
                .iter()
                .filter(|(key, entry)| {
                    *key != keep && !matches!(entry.state, EntryState::Loading { .. })
                })
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(key, _)| key.clone());
            let Some(victim) = victim else {
                break;
            };
            if let Some(removed) = self.entries.remove(&victim)
                && let EntryState::Ready(art) = removed.state
            {
                cx.drop_image(art.image, None);
            }
        }
    }

    fn drop_all(&mut self, cx: &mut App) {
        for (_, entry) in self.entries.drain() {
            if let EntryState::Ready(art) = entry.state {
                cx.drop_image(art.image, None);
            }
        }
    }

    /// Number of entries currently tracked in the cache (loading, ready, and missing).
    #[cfg(test)]
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the cache holds no entries.
    #[cfg(test)]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether `path` is negatively cached as missing.
    #[cfg(test)]
    #[must_use]
    pub fn is_missing(&self, path: &str) -> bool {
        self.entries
            .get(path)
            .is_some_and(|entry| matches!(entry.state, EntryState::Missing))
    }

    /// Whether `path` is cached as a decoded image.
    #[cfg(test)]
    #[must_use]
    pub fn is_ready(&self, path: &str) -> bool {
        self.entries
            .get(path)
            .is_some_and(|entry| matches!(entry.state, EntryState::Ready(_)))
    }
}

impl ImageCache for ItemArtCache {
    fn load(
        &mut self,
        resource: &Resource,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        let Resource::Embedded(path) = resource else {
            return None;
        };
        let waiter = Some(window.current_view());
        self.get_or_load(path, waiter, cx).map(|art| Ok(art.image))
    }
}

/// Resolves the canonical GPUI asset path (`"<game>/items/..."`) for an item when the game has an
/// item art manifest and the item matches it.
#[must_use]
pub fn item_art_asset_path(
    session: &BuildSession,
    game: Game,
    raw: &str,
    base_name: Option<&str>,
    base_id: Option<&str>,
) -> Option<SharedString> {
    let rel = session.resolve_item_art(game, raw, base_name, base_id)?;
    Some(SharedString::from(asset_path(game, &rel)))
}

/// Loads the game asset manifest and item art asset path for an item of `game`.
#[must_use]
pub fn card_manifests(
    session: &BuildSession,
    game: Game,
    raw: &str,
    base_name: Option<&str>,
    base_id: Option<&str>,
) -> (
    Option<Arc<pob_data_gen::assets::GameAssetManifest>>,
    Option<SharedString>,
) {
    let manifest = session.assets().game_asset_manifest(game).ok().flatten();
    let art = item_art_asset_path(session, game, raw, base_name, base_id);
    (manifest, art)
}

fn load_for_window(path: &SharedString, window: &Window, cx: &mut App) -> Option<DecodedItemArt> {
    let cache = item_art_cache(cx);
    let waiter = Some(window.current_view());
    cache.update(cx, |cache, cx| cache.get_or_load(path, waiter, cx))
}

fn render_decoded_art(image: Arc<RenderImage>, width: f32, height: f32) -> AnyElement {
    img(image)
        .w(px(width))
        .h(px(height))
        .flex_none()
        .object_fit(ObjectFit::Contain)
        .into_any_element()
}

/// Renders a small item art thumbnail fitted inside `size_px` square, or `None` while loading or
/// when the art is missing.
pub fn render_item_art_thumb(
    path: &SharedString,
    size_px: f32,
    window: &Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let art = load_for_window(path, window, cx)?;
    Some(render_decoded_art(art.image, size_px, size_px))
}

/// Renders item art for an item card header area, sized by its inventory cells, returning its
/// logical height and element, or `None` while loading or when the art is missing.
pub fn render_item_art_card(
    path: &SharedString,
    window: &Window,
    cx: &mut App,
) -> Option<(f32, AnyElement)> {
    let art = load_for_window(path, window, cx)?;
    let (width, height) = card_art_size(art.width, art.height);
    Some((height, render_decoded_art(art.image, width, height)))
}

/// Decodes item art bytes (`WebP`, `PNG`, `JPEG`) into a GPUI [`DecodedItemArt`], compositing
/// 3-panel flask sprite strips into a single filled flask image.
#[must_use]
pub fn decode_item_art(path: &str, bytes: &[u8]) -> Option<DecodedItemArt> {
    let mut rgba = image::load_from_memory(bytes).ok()?.to_rgba8();
    if is_flask_strip(path, rgba.width(), rgba.height()) {
        rgba = composite_flask_strip(&rgba);
    }
    let (width, height) = rgba.dimensions();
    if width == 0 || height == 0 {
        return None;
    }
    // GPUI RenderImage expects BGRA pixels.
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(DecodedItemArt {
        image: Arc::new(RenderImage::new(vec![Frame::new(rgba)])),
        width,
        height,
    })
}

/// Returns whether `path` is a 3-panel flask strip (`front | back | liquid`, ~3:2 aspect ratio).
fn is_flask_strip(path: &str, width: u32, height: u32) -> bool {
    let lower = path.to_ascii_lowercase();
    let is_flask = lower.contains("/items/flasks/") || lower.starts_with("items/flasks/");
    is_flask && width >= 3 && height > 0 && width * 2 + 6 >= height * 3
}

/// Composites a 3-panel flask sprite strip (`front | back | liquid`) into one filled flask by
/// layering back -> liquid -> front.
#[must_use]
pub(crate) fn composite_flask_strip(strip: &RgbaImage) -> RgbaImage {
    let panel_w = strip.width() / 3;
    let height = strip.height();
    let mut out = RgbaImage::new(panel_w, height);
    for y in 0..height {
        for x in 0..panel_w {
            let front = strip.get_pixel(x, y).0;
            let back = strip.get_pixel(x + panel_w, y).0;
            let liquid = strip.get_pixel(x + panel_w * 2, y).0;
            let merged = alpha_over(alpha_over(back, liquid), front);
            out.put_pixel(x, y, image::Rgba(merged));
        }
    }
    out
}

/// Standard Porter-Duff source-over blending of non-premultiplied RGBA pixels.
fn alpha_over(dst: [u8; 4], src: [u8; 4]) -> [u8; 4] {
    let sa = f32::from(src[3]) / 255.0;
    let da = f32::from(dst[3]) / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 0.0 {
        return [0, 0, 0, 0];
    }
    let blend = |s: u8, d: u8| -> u8 {
        let value = (f32::from(s) * sa + f32::from(d) * da * (1.0 - sa)) / out_a;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "Clamped to 0..=255."
        )]
        let byte = value.round().clamp(0.0, 255.0) as u8;
        byte
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Clamped to 0..=255."
    )]
    let a = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
    [
        blend(src[0], dst[0]),
        blend(src[1], dst[1]),
        blend(src[2], dst[2]),
        a,
    ]
}

/// Infers inventory `(width_cells, height_cells)` from decoded pixel dimensions on the game's
/// standard 2D item grids (`104+4`, `78`, or `47` px per cell).
#[must_use]
pub fn infer_item_cells(width: u32, height: u32) -> Option<(u8, u8)> {
    if width == 0 || height == 0 {
        return None;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "Item texture dimensions are at most a few thousand pixels."
    )]
    let (w, h) = (width as f32, height as f32);
    let mut best: Option<(f32, u8, u8)> = None;
    for (step, pad) in CELL_GRIDS {
        let cw = ((w - pad) / step).round().clamp(1.0, 2.0);
        let ch = ((h - pad) / step).round().clamp(1.0, 4.0);
        let err = (w - (cw * step + pad)).abs() + (h - (ch * step + pad)).abs();
        if err <= step * 0.25 && best.is_none_or(|(best_err, ..)| err < best_err) {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "Clamped to 1..=4."
            )]
            let cells = (cw as u8, ch as u8);
            best = Some((err, cells.0, cells.1));
        }
    }
    best.map(|(_, cw, ch)| (cw, ch))
}

/// Computes the logical display `(width, height)` for item art on an item card, sizing by the
/// item's inventory cell count when recognized and preserving aspect ratio otherwise.
#[must_use]
pub fn card_art_size(width: u32, height: u32) -> (f32, f32) {
    if let Some((cw, ch)) = infer_item_cells(width, height) {
        return (f32::from(cw) * CARD_CELL_PX, f32::from(ch) * CARD_CELL_PX);
    }
    if width == 0 || height == 0 {
        return (CARD_CELL_PX, CARD_CELL_PX);
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "Item texture dimensions are at most a few thousand pixels."
    )]
    let (w, h) = (width as f32, height as f32);
    let max_w = 2.0 * CARD_CELL_PX;
    let max_h = 4.0 * CARD_CELL_PX;
    let ratio = w / h;
    if (ratio - 1.0).abs() < 0.15 {
        let side = if width >= 256 {
            2.0 * CARD_CELL_PX
        } else {
            CARD_CELL_PX
        };
        return (side, side);
    }
    let scale = (max_w / w).min(max_h / h);
    (
        (w * scale).clamp(CARD_CELL_PX * 0.5, max_w),
        (h * scale).clamp(CARD_CELL_PX * 0.5, max_h),
    )
}
