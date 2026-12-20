//! Decodes the art that the tree of a build draws before the tree shows, so that the first
//! paint of the tree does not wait for it. The art of a `PoE` 2 tree takes about half a second
//! to decode in a release build.

use std::sync::Arc;

use gpui::BackgroundExecutor;
use pob_session::{BuildSession, SessionError};
use pob_tree_model::art::ImageId;
use pob_tree_model::camera::Camera;
use pob_tree_model::draw::{DrawItem, DrawList};
use pob_tree_model::geometry::{Point, Size};
use pob_tree_model::scene::{PointerMarks, TreeScene};
use rustc_hash::FxHashSet;

use super::job::SceneParts;
use crate::tabs::tree::model::{BuildTree, TreeData};
use crate::tabs::tree::raster::art_cache::TreeArtCache;
use crate::tabs::tree::view::node_bounds;

/// The tree units around the nodes that the art covers, such as the class backgrounds.
const ART_MARGIN: f64 = 5000.0;

/// The tree of the build of `session` with the art of `art_cache`, as a raster job reads it.
/// `None` without a build or game data.
///
/// # Errors
///
/// Returns an error if the session cannot be read or calculated.
pub(crate) fn session_parts(
    session: &BuildSession,
    art_cache: &TreeArtCache,
) -> Result<Option<SceneParts>, SessionError> {
    let Some(view) = session.build_view()? else {
        return Ok(None);
    };
    let Some(data) = TreeData::load(session, view.game, art_cache)? else {
        return Ok(None);
    };
    let tree = BuildTree::new(&data, Some(&view));
    Ok(Some(SceneParts::base(&data, &tree)))
}

/// The images that the base layer of the whole tree of `parts` draws and that have not decoded.
/// The tree draws at full size, so that no art is too small to draw.
pub(crate) fn undecoded_images(parts: &SceneParts) -> Vec<ImageId> {
    let Some(art) = parts.art.as_deref() else {
        return Vec::new();
    };
    let Some((min, max)) = node_bounds(&parts.graph) else {
        return Vec::new();
    };
    let pointer = PointerMarks::default();
    let scene = TreeScene {
        graph: &parts.graph,
        art: Some(art),
        camera: Camera {
            scale: 1.0,
            offset: Point::new(ART_MARGIN - min.x, ART_MARGIN - min.y),
        },
        size: Size::new(
            max.x - min.x + ART_MARGIN * 2.0,
            max.y - min.y + ART_MARGIN * 2.0,
        ),
        build: &parts.build,
        pointer: &pointer,
        ring_clock: 0.0,
    };
    let mut seen = FxHashSet::default();
    DrawList::base(&scene)
        .items
        .iter()
        .filter_map(image_of)
        .filter(|&id| !parts.pixmaps.is_decoded(id) && seen.insert(id))
        .collect()
}

fn image_of(item: &DrawItem) -> Option<ImageId> {
    match item {
        DrawItem::Tile(tile) => Some(tile.image),
        DrawItem::Sprite(sprite) => Some(sprite.image),
        DrawItem::StraightConnector(connector) => Some(connector.image),
        DrawItem::OrbitConnector(connector) => Some(connector.image),
        DrawItem::Clear(_) | DrawItem::Stroke(_) | DrawItem::Fill(_) | DrawItem::Text(_) => None,
    }
}

/// Decodes the images that the base layer of the tree of `parts` draws on the threads of
/// `executor`, an image on each thread. A raster job that needs an image while it decodes waits
/// for this decode.
pub(crate) fn warm(parts: SceneParts, executor: &BackgroundExecutor) {
    let threads = executor.clone();
    executor
        .spawn(async move {
            for id in undecoded_images(&parts) {
                let pixmaps = Arc::clone(&parts.pixmaps);
                threads.spawn(async move { pixmaps.decode(id) }).detach();
            }
        })
        .detach();
}
