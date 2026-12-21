//! The current tiles of a layer, its fallback, and its pending raster work.

mod draw;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use gpui::RenderImage;
use rustc_hash::FxHashMap;

use super::batch::{RasterBatch, RasterTicket};
use super::cache::{BASE_BYTES, OVERLAY_BYTES, RecentLayers};
use super::grid::{TileGrid, TileIndex};
use super::job::PaintedTile;

pub(crate) use self::draw::TileDraw;

/// The tiles that a layer shows: its content revision on a grid.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LayerKey {
    pub(crate) revision: u64,
    pub(crate) grid: TileGrid,
}

impl LayerKey {
    /// Whether `other` has the same tiles: the same content on a matching grid.
    pub(super) fn matches(self, other: Self) -> bool {
        self.revision == other.revision && self.grid.matches(other.grid)
    }

    /// Whether `other` shows the same content at the same device scale, at any zoom.
    #[expect(
        clippy::float_cmp,
        reason = "the device scale is copied from the window, so equal scales are bit-equal"
    )]
    pub(super) fn same_content(self, other: Self) -> bool {
        self.revision == other.revision && self.grid.device == other.grid.device
    }
}

#[derive(Debug)]
pub(super) struct Layer {
    pub(super) key: LayerKey,
    pub(super) tiles: FxHashMap<TileIndex, Option<Arc<RenderImage>>>,
    /// Whether the layer covered the view on its own grid.
    covered: bool,
    /// Whether the layer also had its prepared margin around that view.
    prepared: bool,
    /// The tiles of the last view that showed the layer.
    pub(super) shown: Vec<TileIndex>,
}

impl Layer {
    fn covers(&self, tiles: &[TileIndex]) -> bool {
        tiles.iter().all(|tile| self.tiles.contains_key(tile))
    }

    /// Drops the tiles outside `tiles` and moves their images to `retired`.
    pub(super) fn keep_only(&mut self, tiles: &[TileIndex], retired: &mut Vec<Arc<RenderImage>>) {
        self.tiles.retain(|tile, image| {
            let kept = tiles.contains(tile);
            if !kept && let Some(image) = image.take() {
                retired.push(image);
            }
            kept
        });
    }

    pub(super) fn images(self) -> impl Iterator<Item = Arc<RenderImage>> {
        self.tiles.into_values().flatten()
    }
}

/// Paint visible tiles in one batch. Limit the size of background prefetch batches.
const PREFETCH_BATCH_TILES: usize = 16;

#[derive(Debug)]
struct Pending {
    tiles: Arc<[TileIndex]>,
    ticket: RasterTicket,
}

/// The tiles of one layer.
#[derive(Debug)]
pub(crate) struct LayerSlot {
    transparent: bool,
    current: Option<Layer>,
    previous: Option<Layer>,
    recent: RecentLayers,
    pending: Option<Pending>,
    retired: Vec<Arc<RenderImage>>,
}

impl LayerSlot {
    pub(crate) fn opaque() -> Self {
        Self::new(false, BASE_BYTES)
    }

    pub(crate) fn transparent() -> Self {
        Self::new(true, OVERLAY_BYTES)
    }

    fn new(transparent: bool, budget: usize) -> Self {
        Self {
            transparent,
            current: None,
            previous: None,
            recent: RecentLayers::new(budget),
            pending: None,
            retired: Vec::new(),
        }
    }

    /// Shows `key` and requests visible tiles before prefetch tiles. A reused layer keeps its
    /// own key, so its new tiles paint at its scale.
    pub(crate) fn want(
        &mut self,
        key: LayerKey,
        (visible, prefetch, keep): (&[TileIndex], &[TileIndex], &[TileIndex]),
    ) -> Option<RasterBatch> {
        if self
            .current
            .as_ref()
            .is_none_or(|layer| !layer.key.matches(key))
        {
            self.cancel();
            self.replace(key, visible);
        }
        let current = self.current.as_mut()?;
        let key = current.key;
        current.keep_only(keep, &mut self.retired);
        current.shown.clear();
        current.shown.extend_from_slice(visible);
        current.covered = !visible.is_empty() && current.covers(visible);
        current.prepared = current.covered && current.covers(prefetch);
        let (covered, prepared) = (current.covered, current.prepared);
        // Until the margin is ready, a fallback of the same content can cover the next zoom-out
        // step better. A fallback of other content must not show again.
        if let Some(previous) = self
            .previous
            .take_if(|layer| prepared || (covered && !layer.key.same_content(key)))
        {
            self.retain(previous, key);
        }

        let current = self.current.as_ref()?;
        let mut needed = missing(current, visible);
        if let Some(pending) = &self.pending {
            if needed.iter().all(|tile| pending.tiles.contains(tile)) {
                return None;
            }
            self.cancel();
        }
        if needed.is_empty() {
            needed = missing(self.current.as_ref()?, prefetch);
            if let Some((&first, &last)) = visible.first().zip(visible.last()) {
                needed.sort_by_key(|&(x, y)| {
                    let dx = (first.0 - x).max(x - last.0).max(0);
                    let dy = (first.1 - y).max(y - last.1).max(0);
                    (dx.max(dy), dx + dy)
                });
            }
            needed.truncate(PREFETCH_BATCH_TILES);
        }
        if needed.is_empty() {
            return None;
        }
        let tiles: Arc<[_]> = needed.into();
        let ticket = RasterTicket::default();
        self.pending = Some(Pending {
            tiles: Arc::clone(&tiles),
            ticket: ticket.clone(),
        });
        Some(RasterBatch { key, tiles, ticket })
    }

    fn replace(&mut self, key: LayerKey, visible: &[TileIndex]) {
        self.recent.retain_content(key, &mut self.retired);
        let next = if self
            .previous
            .as_ref()
            .is_some_and(|layer| layer.key.matches(key))
        {
            self.previous.take()
        } else {
            self.recent.take(key)
        };
        let fresh = next.unwrap_or_else(|| Layer {
            key,
            tiles: FxHashMap::default(),
            covered: false,
            prepared: false,
            shown: Vec::new(),
        });
        let Some(old) = self.current.replace(fresh) else {
            return;
        };
        let old_covers = if old.key.grid.matches(key.grid) {
            !visible.is_empty() && old.covers(visible)
        } else {
            old.covered
        };
        // During a gesture, a layer that covers only its view does not replace a prepared one.
        let keep_previous = !old.prepared
            && self
                .previous
                .as_ref()
                .is_some_and(|layer| layer.prepared && layer.key.same_content(key));
        if (old_covers && !keep_previous) || (self.previous.is_none() && !old.tiles.is_empty()) {
            if let Some(previous) = self.previous.replace(old) {
                self.retain(previous, key);
            }
        } else {
            self.retain(old, key);
        }
    }

    fn retain(&mut self, layer: Layer, current: LayerKey) {
        if layer.key.same_content(current) {
            self.recent.remember(layer, &mut self.retired);
        } else {
            self.retired.extend(layer.images());
        }
    }

    /// Accepts tiles only from the pending request, even after a return to the same key.
    pub(crate) fn finish(&mut self, ticket: &RasterTicket, painted: Vec<PaintedTile>) -> bool {
        if !self
            .pending
            .as_ref()
            .is_some_and(|job| job.ticket.matches(ticket))
        {
            return false;
        }
        self.pending = None;
        if let Some(current) = &mut self.current {
            current.tiles.extend(painted);
        }
        true
    }

    pub(crate) fn cancel(&mut self) {
        if let Some(pending) = self.pending.take() {
            pending.ticket.cancel();
        }
    }

    pub(crate) fn take_retired(&mut self) -> Vec<Arc<RenderImage>> {
        std::mem::take(&mut self.retired)
    }

    pub(crate) fn clear(&mut self) {
        self.cancel();
        for layer in [self.current.take(), self.previous.take()]
            .into_iter()
            .flatten()
        {
            self.retired.extend(layer.images());
        }
        self.recent.clear(&mut self.retired);
    }
}

impl Drop for LayerSlot {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn missing(layer: &Layer, tiles: &[TileIndex]) -> Vec<TileIndex> {
    tiles
        .iter()
        .filter(|tile| !layer.tiles.contains_key(tile))
        .copied()
        .collect()
}

#[cfg(test)]
impl LayerSlot {
    pub(crate) fn probe_state(&self, visible: &[TileIndex]) -> (bool, usize) {
        let exact = self
            .current
            .as_ref()
            .is_some_and(|layer| layer.covers(visible));
        let images = self
            .current
            .iter()
            .chain(&self.previous)
            .chain(self.recent.newest_first())
            .flat_map(|layer| layer.tiles.values())
            .filter(|image| image.is_some())
            .count();
        (exact, images)
    }
}
