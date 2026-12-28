//! Lazy asynchronous decoding and bounded LRU caching of 2D item art images.
//!
//! Item art is never decoded on the UI thread and missing art renders nothing (no placeholder
//! box). Decoded images are shared across item lists, equipment slots, databases, and item cards.

use std::collections::BTreeMap;
use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext, AssetSource, Entity, EntityId, Global, ImageCache,
    ImageCacheError, Img, IntoElement, ObjectFit, RenderImage, Resource, SharedString, Styled,
    StyledImage, Task, WeakEntity, Window, img, px,
};
use image::{Frame, RgbaImage};
use pob_core::Game;
use pob_data_gen::item_art::{ItemArtManifest, ItemCells};
use pob_session::BuildSession;
use pob_session::assets::item_art::ItemArtSource;
use rustc_hash::FxHashMap;

use super::asset_path;

/// Maximum number of decoded item art images retained in memory.
pub const DEFAULT_CACHE_CAPACITY: usize = 512;

/// Logical pixels per inventory cell on an item card.
const CARD_CELL_PX: f32 = 36.0;

/// A decoded item art image ready for GPU upload, with its logical pixel dimensions.
#[derive(Clone)]
pub struct DecodedItemArt {
    /// Decoded BGRA image for GPUI rendering.
    pub image: Arc<RenderImage>,
    /// Width in pixels (after compositing 3-panel strips).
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

/// The art of an item: its GPUI asset path and the inventory size of its base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemArtAsset {
    /// Canonical GPUI asset path (`"<game>/items/..."`).
    pub path: SharedString,
    /// Inventory size of the base item, when the base is known.
    pub cells: Option<ItemCells>,
    /// GPUI asset paths of the socketed runes, by rune name.
    pub runes: BTreeMap<String, SharedString>,
    /// GPUI asset path of the catalyst.
    pub catalyst: Option<SharedString>,
}

/// The item art manifest of `game`, when the game data has one.
#[must_use]
pub fn item_art_manifest(session: &BuildSession, game: Game) -> Option<Arc<ItemArtManifest>> {
    session.assets().item_art_manifest(game).ok().flatten()
}

/// The GPUI asset path of the art of base item `base_id`.
#[must_use]
pub fn base_art_path(manifest: &ItemArtManifest, base_id: &str) -> Option<SharedString> {
    let path = manifest.bases.get(base_id)?;
    Some(asset_path(manifest.game, path).into())
}

/// Resolves the art of an item when the game has an item art manifest and the item matches it.
#[must_use]
pub fn item_art_asset(
    session: &BuildSession,
    game: Game,
    source: ItemArtSource<'_>,
) -> Option<ItemArtAsset> {
    let art = session.resolve_item_art(game, source)?;
    Some(ItemArtAsset {
        path: SharedString::from(asset_path(game, &art.path)),
        cells: art.cells,
        runes: art
            .runes
            .into_iter()
            .map(|(name, path)| (name, asset_path(game, &path).into()))
            .collect(),
        catalyst: art.catalyst.map(|path| asset_path(game, &path).into()),
    })
}

/// Loads the game asset manifest and item art for an item of `game`.
#[must_use]
pub fn card_manifests(
    session: &BuildSession,
    game: Game,
    source: ItemArtSource<'_>,
) -> (
    Option<Arc<pob_data_gen::assets::GameAssetManifest>>,
    Option<ItemArtAsset>,
) {
    let manifest = session.assets().game_asset_manifest(game).ok().flatten();
    let art = item_art_asset(session, game, source);
    (manifest, art)
}

fn load_for_window(path: &SharedString, window: &Window, cx: &mut App) -> Option<DecodedItemArt> {
    let cache = item_art_cache(cx);
    let waiter = Some(window.current_view());
    cache.update(cx, |cache, cx| cache.get_or_load(path, waiter, cx))
}

fn render_decoded_art(image: Arc<RenderImage>, width: f32, height: f32) -> Img {
    img(image)
        .w(px(width))
        .h(px(height))
        .flex_none()
        .object_fit(ObjectFit::Contain)
}

/// Renders a square icon of `size_px` from item art or an interface image, without its colors when
/// `is_gray`. `None` while loading or when the art is missing.
pub fn render_art_icon(
    path: &SharedString,
    size_px: f32,
    is_gray: bool,
    window: &Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let art = load_for_window(path, window, cx)?;
    let icon = render_decoded_art(art.image, size_px, size_px).grayscale(is_gray);
    Some(icon.into_any_element())
}

/// Renders a small item art thumbnail fitted inside `size_px` square, or `None` while loading or
/// when the art is missing.
pub fn render_item_art_thumb(
    path: &SharedString,
    size_px: f32,
    window: &Window,
    cx: &mut App,
) -> Option<AnyElement> {
    render_item_art_box(path, (size_px, size_px), window, cx)
}

/// Renders item art fitted inside a box of a width and a height, or `None` while loading or when
/// the art is missing.
pub fn render_item_art_box(
    path: &SharedString,
    (width, height): (f32, f32),
    window: &Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let art = load_for_window(path, window, cx)?;
    Some(render_decoded_art(art.image, width, height).into_any_element())
}

/// Renders item art for an item card header area, sized by the inventory cells of its base,
/// returning its logical height and element, or `None` while loading or when the art is missing.
pub fn render_item_art_card(
    art: &ItemArtAsset,
    window: &Window,
    cx: &mut App,
) -> Option<(f32, AnyElement)> {
    let decoded = load_for_window(&art.path, window, cx)?;
    let (width, height) = card_art_size(art.cells, decoded.width, decoded.height);
    let art = render_decoded_art(decoded.image, width, height);
    Some((height, art.into_any_element()))
}

/// Decodes item art bytes (`WebP`, `PNG`, `JPEG`) into a GPUI [`DecodedItemArt`], compositing
/// 3-panel flask and gem strips into a single image.
#[must_use]
pub fn decode_item_art(path: &str, bytes: &[u8]) -> Option<DecodedItemArt> {
    let mut rgba = image::load_from_memory(bytes).ok()?.to_rgba8();
    if is_layer_strip(path, rgba.width(), rgba.height()) {
        rgba = composite_layer_strip(&rgba);
    }
    let (width, height) = rgba.dimensions();
    if width == 0 || height == 0 {
        return None;
    }
    // GPUI RenderImage expects BGRA pixels.
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let [red, green, blue, alpha] = *pixel;
        *pixel = [blue, green, red, alpha];
    }
    Some(DecodedItemArt {
        image: Arc::new(RenderImage::new(vec![Frame::new(rgba)])),
        width,
        height,
    })
}

/// Returns whether `path` is a 3-panel strip: a flask (`front | back | liquid`, ~3:2 aspect ratio)
/// or a `PoE` 1 active gem (`ornament | back | stone`, ~3:1 aspect ratio).
fn is_layer_strip(path: &str, width: u32, height: u32) -> bool {
    let lower = path.to_ascii_lowercase();
    let is_layered = ["items/flasks/", "items/gems/"]
        .iter()
        .any(|dir| lower.starts_with(dir) || lower.contains(&format!("/{dir}")));
    is_layered && width >= 3 && height > 0 && width * 2 + 6 >= height * 3
}

/// Composites a 3-panel strip (`front | back | middle`) into one image by layering back -> middle
/// -> front.
#[must_use]
pub(crate) fn composite_layer_strip(strip: &RgbaImage) -> RgbaImage {
    let panel_w = strip.width() / 3;
    let height = strip.height();
    let mut out = RgbaImage::new(panel_w, height);
    for y in 0..height {
        for x in 0..panel_w {
            let front = strip.get_pixel(x, y).0;
            let back = strip.get_pixel(x + panel_w, y).0;
            let middle = strip.get_pixel(x + panel_w * 2, y).0;
            let merged = alpha_over(alpha_over(back, middle), front);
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

/// Computes the logical display `(width, height)` for item art on an item card: the inventory
/// cells of the item's base, or the art's aspect ratio when the base is unknown.
#[must_use]
pub fn card_art_size(cells: Option<ItemCells>, width: u32, height: u32) -> (f32, f32) {
    if let Some(cells) = cells {
        return (
            f32::from(cells.width) * CARD_CELL_PX,
            f32::from(cells.height) * CARD_CELL_PX,
        );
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
