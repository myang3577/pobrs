//! One raster job: the draw list of a layer for some tiles, painted into GPU images.

use std::sync::Arc;

use gpui::RenderImage;
use pob_tree_model::art::TreeArt;
use pob_tree_model::draw::DrawList;
use pob_tree_model::layout::TreeGraph;
use pob_tree_model::scene::{BuildMarks, PointerMarks, TreeScene};
use tiny_skia::Pixmap;

use super::batch::RasterBatch;
use super::grid::{TileIndex, paint_tiles};
use crate::tabs::tree::model::{BuildTree, TreeData};
use crate::tabs::tree::raster::ArtPixmaps;

/// The layer that a job paints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LayerKind {
    /// The tree without the marks of the pointer: opaque tiles.
    Base,
    /// The marks of the pointer and the turning rings: transparent tiles over the base.
    Overlay,
}

/// What one drawing of the tree reads, owned so that a job runs on another thread.
#[derive(Debug, Clone)]
pub(crate) struct SceneParts {
    pub(crate) graph: Arc<TreeGraph>,
    pub(crate) art: Option<Arc<TreeArt>>,
    pub(crate) pixmaps: Arc<ArtPixmaps>,
    pub(crate) build: Arc<BuildMarks>,
    pub(crate) pointer: Arc<PointerMarks>,
    pub(crate) ring_clock: f64,
}

impl SceneParts {
    /// The tree of `data` as `build` shows it, without the marks of the pointer.
    pub(crate) fn base(data: &TreeData, build: &BuildTree) -> Self {
        Self {
            graph: Arc::clone(&build.graph),
            art: data.art.clone(),
            pixmaps: Arc::clone(&data.pixmaps),
            build: Arc::clone(&build.marks),
            pointer: Arc::default(),
            ring_clock: 0.0,
        }
    }
}

/// A painted tile: its image, or `None` for an overlay tile without items.
pub(crate) type PaintedTile = (TileIndex, Option<Arc<RenderImage>>);

/// Paints the requested tiles of the layer.
pub(crate) fn run(parts: &SceneParts, kind: LayerKind, batch: &RasterBatch) -> Vec<PaintedTile> {
    let grid = batch.key.grid;
    let tiles = &batch.tiles;
    let ticket = &batch.ticket;
    if ticket.canceled() {
        return Vec::new();
    }
    let Some(region) = grid.region(tiles) else {
        return Vec::new();
    };
    let scene = TreeScene {
        graph: &parts.graph,
        art: parts.art.as_deref(),
        camera: grid.region_camera(region),
        size: region.size,
        build: &parts.build,
        pointer: &parts.pointer,
        ring_clock: parts.ring_clock,
    };
    let list = match kind {
        LayerKind::Base => DrawList::base(&scene),
        LayerKind::Overlay => DrawList::overlay(&scene),
    };
    let transparent = kind == LayerKind::Overlay;
    paint_tiles(
        &list.items,
        (grid, region),
        tiles,
        &parts.pixmaps,
        transparent,
        ticket,
    )
    .into_iter()
    .take_while(|_| !ticket.canceled())
    .map(|(tile, pixmap)| (tile, pixmap.map(|pixmap| render_image(pixmap, transparent))))
    .collect()
}

/// The pixmap as a GPU image: BGRA with straight alpha, as gpui blends images.
pub(crate) fn render_image(pixmap: Pixmap, transparent: bool) -> Arc<RenderImage> {
    let (width, height) = (pixmap.width(), pixmap.height());
    let mut pixels = if transparent {
        pixmap.take_demultiplied()
    } else {
        pixmap.take()
    };
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let [red, green, blue, alpha] = *pixel;
        *pixel = [blue, green, red, alpha];
    }
    let buffer = image::RgbaImage::from_raw(width, height, pixels)
        .unwrap_or_else(|| image::RgbaImage::new(width, height));
    Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]))
}
