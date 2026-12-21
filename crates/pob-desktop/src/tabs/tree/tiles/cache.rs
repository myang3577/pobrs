//! Least recently used layers of exact zoom tiles.

use std::collections::VecDeque;
use std::sync::Arc;

use gpui::RenderImage;

use super::grid::TILE_PX;
use super::layer::{Layer, LayerKey};

/// The BGRA pixels of one raster tile, which its `RenderImage` owns.
const TILE_BYTES: usize = TILE_PX as usize * TILE_PX as usize * 4;
const MIB: usize = 1024 * 1024;

/// Cache limits for inactive layers, apart from the current and previous drawable layers.
pub(super) const BASE_BYTES: usize = 112 * MIB;
pub(super) const OVERLAY_BYTES: usize = 16 * MIB;

#[derive(Debug)]
pub(super) struct RecentLayers {
    layers: VecDeque<Layer>,
    budget: usize,
}

impl RecentLayers {
    pub(super) fn new(budget: usize) -> Self {
        Self {
            layers: VecDeque::new(),
            budget,
        }
    }

    pub(super) fn newest_first(&self) -> impl Iterator<Item = &Layer> {
        self.layers.iter().rev()
    }

    pub(super) fn take(&mut self, key: LayerKey) -> Option<Layer> {
        let index = self
            .layers
            .iter()
            .position(|layer| layer.key.matches(key))?;
        self.layers.remove(index)
    }

    /// Keeps the shown tiles of `layer`: more zoom levels fit the budget, and the prefetch of a
    /// reused layer paints its margin again.
    pub(super) fn remember(&mut self, mut layer: Layer, retired: &mut Vec<Arc<RenderImage>>) {
        let shown = std::mem::take(&mut layer.shown);
        layer.keep_only(&shown, retired);
        layer.shown = shown;
        if layer.tiles.is_empty() {
            return;
        }
        let bytes = layer_bytes(&layer);
        if bytes > self.budget {
            retired.extend(layer.images());
            return;
        }
        let mut total = self.layers.iter().map(layer_bytes).sum::<usize>() + bytes;
        while total > self.budget
            && let Some(oldest) = self.layers.pop_front()
        {
            total -= layer_bytes(&oldest);
            retired.extend(oldest.images());
        }
        self.layers.push_back(layer);
    }

    pub(super) fn retain_content(&mut self, key: LayerKey, retired: &mut Vec<Arc<RenderImage>>) {
        self.layers.retain_mut(|layer| {
            let keep = layer.key.same_content(key);
            if !keep {
                retired.extend(std::mem::take(&mut layer.tiles).into_values().flatten());
            }
            keep
        });
    }

    pub(super) fn clear(&mut self, retired: &mut Vec<Arc<RenderImage>>) {
        retired.extend(self.layers.drain(..).flat_map(Layer::images));
    }
}

fn layer_bytes(layer: &Layer) -> usize {
    // Count empty overlay entries too, so a long gesture cannot retain unlimited metadata.
    let entries = size_of::<Layer>() + layer.tiles.capacity() * 64;
    entries + layer.tiles.values().filter(|image| image.is_some()).count() * TILE_BYTES
}
