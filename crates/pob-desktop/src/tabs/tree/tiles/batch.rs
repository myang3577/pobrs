//! An independently cancellable request for raster tiles.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::grid::TileIndex;
use super::layer::LayerKey;

/// The cancel flag of one batch, shared by the layer and the job that paints it.
#[derive(Debug, Clone, Default)]
pub(crate) struct RasterTicket(Arc<AtomicBool>);

impl RasterTicket {
    pub(crate) fn canceled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    pub(super) fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub(super) fn matches(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// The tiles of one layer that one job paints.
#[derive(Debug)]
pub(crate) struct RasterBatch {
    pub(crate) key: LayerKey,
    pub(crate) tiles: Arc<[TileIndex]>,
    pub(crate) ticket: RasterTicket,
}
