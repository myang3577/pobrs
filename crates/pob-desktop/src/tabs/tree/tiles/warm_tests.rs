//! Tests of the art warm-up: after it, the first paint of the tree decodes no art.

use std::sync::Arc;

use pob_core::Game;
use pob_fixtures::DesktopFixture;
use pob_session::{BuildSession, SessionKind};
use pob_tree_model::camera::Camera;
use pob_tree_model::geometry::Size;

use super::batch::{RasterBatch, RasterTicket};
use super::grid::TileGrid;
use super::job::{self, LayerKind, SceneParts};
use super::layer::LayerKey;
use super::warm::{session_parts, undecoded_images};
use crate::tabs::tree::raster::art_cache::TreeArtCache;
use crate::tabs::tree::test_support::sessions_with_art;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A session with a new build on the `PoE` 1 test tree and the committed `PoE` 1 tree art.
fn session_with_art(fixture: &DesktopFixture) -> Result<BuildSession, Box<dyn std::error::Error>> {
    let sessions = sessions_with_art(fixture)?;
    let (_, session) = sessions.open(SessionKind::Windowless, Game::Poe1);
    session.new_build(Game::Poe1)?;
    Ok(session)
}

fn scene_parts(
    session: &BuildSession,
    cache: &TreeArtCache,
) -> Result<SceneParts, Box<dyn std::error::Error>> {
    Ok(session_parts(session, cache)?.ok_or("no tree")?)
}

/// Paints the tiles that the first frame of a window shows, at the fit of the tree.
fn first_base_job(parts: &SceneParts) -> usize {
    let size = Size::new(1280.0, 800.0);
    let positions = parts.graph.nodes().iter().map(|node| node.position);
    let camera = Camera::fit(positions, size, 0.0);
    let grid = TileGrid {
        scale: camera.scale,
        device: 2.0,
    };
    let tiles = grid.tiles_in_view(camera, size, 1);
    let batch = RasterBatch {
        key: LayerKey { revision: 0, grid },
        tiles: tiles.into(),
        ticket: RasterTicket::default(),
    };
    job::run(parts, LayerKind::Base, &batch).len()
}

#[test]
fn the_first_base_job_after_the_warm_up_decodes_no_art() -> TestResult {
    let fixture = DesktopFixture::new("tree_art_warm_up")?;
    let session = session_with_art(&fixture)?;

    // Without the warm-up, the first job decodes the art.
    let cold = scene_parts(&session, &TreeArtCache::default())?;
    assert!(first_base_job(&cold) > 0);
    assert!(cold.pixmaps.decoded() > 0, "the job decodes the art");

    let cache = TreeArtCache::default();
    let parts = scene_parts(&session, &cache)?;
    let images = undecoded_images(&parts);
    assert_ne!(images, Vec::new());
    for &id in &images {
        parts.pixmaps.decode(id);
    }
    assert_eq!(undecoded_images(&parts), Vec::new());
    let warmed = parts.pixmaps.decoded();
    assert_eq!(warmed, images.len());

    assert!(first_base_job(&parts) > 0);
    assert_eq!(parts.pixmaps.decoded(), warmed, "the job decoded art");

    // Another tree of the same version, as in another window, shares the decoded art.
    let other = scene_parts(&session, &cache)?;
    assert!(Arc::ptr_eq(&other.pixmaps, &parts.pixmaps));
    assert_eq!(first_base_job(&other), first_base_job(&parts));
    assert_eq!(
        other.pixmaps.decoded(),
        warmed,
        "the other tree decoded art"
    );
    Ok(())
}

#[test]
fn the_art_of_a_version_that_no_tree_uses_is_freed() -> TestResult {
    let fixture = DesktopFixture::new("tree_art_freed")?;
    let session = session_with_art(&fixture)?;
    let cache = TreeArtCache::default();

    let parts = scene_parts(&session, &cache)?;
    let used = undecoded_images(&parts);
    for &id in &used {
        parts.pixmaps.decode(id);
    }
    let pixmaps = Arc::downgrade(&parts.pixmaps);
    let art = parts.art.as_ref().map(Arc::downgrade).ok_or("no art")?;
    drop(parts);
    assert!(pixmaps.upgrade().is_none(), "the cache keeps the images");
    assert!(art.upgrade().is_none(), "the cache keeps the art");

    // A tree that shows the version again reads the art again.
    let again = scene_parts(&session, &cache)?;
    assert_eq!(again.pixmaps.decoded(), 0);
    assert_eq!(undecoded_images(&again).len(), used.len());
    Ok(())
}
