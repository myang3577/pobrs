//! The painted tiles of one layer: the tiles of the shown zoom and content, the last complete
//! tiles that show under them until they are ready, and the one job that paints more.

use std::sync::Arc;

use gpui::RenderImage;
use pob_tree_model::camera::Camera;
use pob_tree_model::geometry::{Point, Size};
use rustc_hash::FxHashMap;

use super::grid::{TileGrid, TileIndex};
use super::job::PaintedTile;

/// The tiles that a layer shows: its content revision on a grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LayerKey {
    /// Changes when the content of the layer changes.
    pub(crate) revision: u64,
    /// The zoom of the tiles.
    pub(crate) grid: TileGrid,
}

/// A tile to paint: its image and its place in view pixels.
#[derive(Debug, Clone)]
pub(crate) struct TileDraw {
    pub(crate) image: Arc<RenderImage>,
    pub(crate) origin: Point,
    pub(crate) size: Size,
}

#[derive(Debug)]
struct Layer {
    key: LayerKey,
    tiles: FxHashMap<TileIndex, Option<Arc<RenderImage>>>,
    /// Whether this layer covered a non-empty view on its own grid.
    covered: bool,
}

impl Layer {
    fn covers(&self, tiles: &[TileIndex]) -> bool {
        tiles.iter().all(|tile| self.tiles.contains_key(tile))
    }

    fn images(self) -> impl Iterator<Item = Arc<RenderImage>> {
        self.tiles.into_values().flatten()
    }
}

/// The tiles of one layer.
#[derive(Debug)]
pub(crate) struct LayerSlot {
    transparent: bool,
    current: Option<Layer>,
    /// The last layer that covered the view. For an opaque layer it shows where the current
    /// layer has no tile yet; for a transparent layer it shows alone until the current layer
    /// covers the view.
    previous: Option<Layer>,
    /// The key of the running job.
    job: Option<LayerKey>,
    /// Images that the window can drop from its atlas.
    retired: Vec<Arc<RenderImage>>,
}

impl LayerSlot {
    /// A slot for an opaque layer.
    pub(crate) fn opaque() -> Self {
        Self::new(false)
    }

    /// A slot for a transparent layer.
    pub(crate) fn transparent() -> Self {
        Self::new(true)
    }

    fn new(transparent: bool) -> Self {
        Self {
            transparent,
            current: None,
            previous: None,
            job: None,
            retired: Vec::new(),
        }
    }
    /// Shows the layer `key`. Returns the tiles that a new job must paint: the `visible` tiles
    /// first, then the `prefetch` tiles. `None` while a job runs or when nothing is missing.
    /// Tiles outside `keep` are dropped.
    pub(crate) fn want(
        &mut self,
        key: LayerKey,
        (visible, prefetch, keep): (&[TileIndex], &[TileIndex], &[TileIndex]),
    ) -> Option<Vec<TileIndex>> {
        if self.current.as_ref().is_none_or(|layer| layer.key != key) {
            self.replace(key, visible);
        }
        let current = self.current.as_mut()?;
        current.tiles.retain(|tile, image| {
            let kept = keep.contains(tile);
            if !kept && let Some(image) = image.take() {
                self.retired.push(image);
            }
            kept
        });
        let covers_visible = current.covers(visible);
        current.covered = !visible.is_empty() && covers_visible;
        if covers_visible && let Some(previous) = self.previous.take() {
            self.retired.extend(previous.images());
        }
        if self.job.is_some() {
            return None;
        }
        let missing = |tiles: &[TileIndex]| -> Vec<TileIndex> {
            tiles
                .iter()
                .filter(|tile| !current.tiles.contains_key(tile))
                .copied()
                .collect()
        };
        let mut needed = missing(visible);
        if needed.is_empty() {
            needed = missing(prefetch);
        }
        (!needed.is_empty()).then(|| {
            self.job = Some(key);
            needed
        })
    }

    /// Makes an empty layer of `key` current. The old current layer becomes the fallback if
    /// it covered the view on its grid; else the older fallback stays.
    fn replace(&mut self, key: LayerKey, visible: &[TileIndex]) {
        let fresh = Layer {
            key,
            tiles: FxHashMap::default(),
            covered: false,
        };
        let Some(old) = self.current.replace(fresh) else {
            return;
        };
        let old_covers = if old.key.grid == key.grid {
            !visible.is_empty() && old.covers(visible)
        } else {
            old.covered
        };
        if old_covers || (self.previous.is_none() && !old.tiles.is_empty()) {
            if let Some(previous) = self.previous.replace(old) {
                self.retired.extend(previous.images());
            }
        } else {
            self.retired.extend(old.images());
        }
    }

    /// Takes the tiles of the job of `key`. Tiles of a layer that is no longer current retire.
    pub(crate) fn finish(&mut self, key: LayerKey, painted: Vec<PaintedTile>) {
        if self.job == Some(key) {
            self.job = None;
        }
        match self.current.as_mut().filter(|layer| layer.key == key) {
            Some(layer) => layer.tiles.extend(painted),
            None => self
                .retired
                .extend(painted.into_iter().filter_map(|(_, image)| image)),
        }
    }

    /// Marks the job of `key` as ended without tiles.
    pub(crate) fn cancel(&mut self, key: LayerKey) {
        if self.job == Some(key) {
            self.job = None;
        }
    }

    /// The tiles to paint under `camera`, in painting order. An opaque layer paints the
    /// fallback under the current tiles; a transparent layer paints only the fallback while it
    /// is kept, then switches cleanly to the current layer.
    pub(crate) fn draws(&self, camera: Camera) -> Vec<TileDraw> {
        let mut draws = Vec::new();
        let layers = if self.transparent {
            [self.previous.as_ref().or(self.current.as_ref()), None]
        } else {
            [self.previous.as_ref(), self.current.as_ref()]
        };
        for layer in layers.into_iter().flatten() {
            let grid = layer.key.grid;
            let zoom = camera.scale / grid.scale;
            let side = grid.tile_side() * zoom;
            for (&tile, image) in &layer.tiles {
                let Some(image) = image else {
                    continue;
                };
                let at = grid.tile_origin(tile);
                draws.push(TileDraw {
                    image: Arc::clone(image),
                    origin: Point::new(
                        at.x.mul_add(zoom, camera.offset.x),
                        at.y.mul_add(zoom, camera.offset.y),
                    ),
                    size: Size::new(side, side),
                });
            }
        }
        draws
    }

    /// Takes the images that no layer shows any more.
    pub(crate) fn take_retired(&mut self) -> Vec<Arc<RenderImage>> {
        std::mem::take(&mut self.retired)
    }

    /// Drops all tiles, as when the tree or its art changes.
    pub(crate) fn clear(&mut self) {
        for layer in [self.current.take(), self.previous.take()]
            .into_iter()
            .flatten()
        {
            self.retired.extend(layer.images());
        }
    }
}
