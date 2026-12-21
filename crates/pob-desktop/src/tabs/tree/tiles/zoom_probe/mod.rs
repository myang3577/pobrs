//! Headless release measurements with committed character-tree art.

mod coverage;
#[cfg(target_os = "macos")]
mod metal;
mod workload;

use std::error::Error;

use pob_core::Game;
use pob_fixtures::DesktopFixture;
use pob_session::assets::AssetStore;
use pob_session::settings::bundled_data::development_data_dir;
use pob_session::{SessionKind, Sessions};
use pob_tree_model::camera::Camera;
use pob_tree_model::geometry::{Point, Size};

use super::job::SceneParts;
use super::warm;
use crate::tabs::tree::raster::art_cache::TreeArtCache;

const VIEW: Size = Size::new(1000.0, 700.0);
const CENTER: Point = Point::new(500.0, 350.0);
const DEVICE: f32 = 2.0;
const START: Camera = Camera {
    scale: 0.20,
    offset: CENTER,
};

type ProbeResult<T> = Result<T, Box<dyn Error>>;

fn real_tree(game: Game) -> ProbeResult<SceneParts> {
    let fixture = DesktopFixture::new("tree_zoom_probe")?;
    let sessions = Sessions::new(fixture.root(), AssetStore::default());
    sessions.load_game_data(&Ok(development_data_dir()));
    let (_, session) = sessions.open(SessionKind::Windowless, game);
    session.new_build(game)?;
    let parts = warm::session_parts(&session, &TreeArtCache::default())?.ok_or("no tree")?;
    assert!(parts.art.is_some(), "the probe requires committed tree art");
    for id in warm::undecoded_images(&parts) {
        parts.pixmaps.decode(id);
    }
    Ok(parts)
}

/// The pinch scales of a gesture out from [`START`]: one trackpad event each 16 ms.
const PINCH_OUT: [f64; 5] = [0.184, 0.16928, 0.15574, 0.14328, 0.13182];

#[test]
#[ignore = "release performance probe using committed tree art"]
fn headless_real_tree_zoom_probe() -> ProbeResult<()> {
    let pinch: Vec<f64> = PINCH_OUT
        .into_iter()
        .chain(PINCH_OUT.into_iter().rev().skip(1))
        .chain([START.scale])
        .collect();
    let cases = [
        workload::Case::new("out to 0.16", &[], vec![0.16]),
        workload::Case::new("out to 0.10", &[], vec![0.10]),
        workload::Case::new("in to 0.25", &[], vec![0.25]),
        workload::Case::new("pinch out and back", &[], pinch.clone()),
        workload::Case::new("pinch out and back about a corner", &[], pinch)
            .about(Point::default()),
        workload::Case::new("back to 0.20 after 0.16", &[0.16], vec![START.scale]),
    ];
    for game in [Game::Poe1, Game::Poe2] {
        let parts = real_tree(game)?;
        for case in &cases {
            workload::measure(&parts, case).report(game, case.name);
        }
    }
    Ok(())
}
