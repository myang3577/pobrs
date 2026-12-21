//! Headless release measurements with committed character-tree art.

mod coverage;
#[cfg(target_os = "macos")]
mod metal;
mod returns;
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
use crate::tabs::tree::canvas::view::ZOOM_STEP;
use crate::tabs::tree::interaction::zoom::pinch_zoom_factor;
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

/// The pinch event of a gesture: one trackpad event each 16 ms.
const PINCH_DELTA: f32 = -0.08;

#[test]
#[ignore = "release performance probe using committed tree art"]
fn headless_real_tree_zoom_probe() -> ProbeResult<()> {
    returns::report();
    let out = pinch_zoom_factor(PINCH_DELTA).ok_or("no pinch zoom")?;
    let pinch: Vec<f64> = [out; 5].into_iter().chain([out.recip(); 5]).collect();
    let mut cases = vec![
        workload::Case::new("zoom key out", &[], vec![ZOOM_STEP.recip()]),
        workload::Case::new("out by half", &[], vec![0.5]),
        workload::Case::new("zoom key in", &[], vec![ZOOM_STEP]),
        workload::Case::new("pinch out and back", &[], pinch.clone()),
        workload::Case::new("pinch out and back about a corner", &[], pinch)
            .about(Point::default()),
    ];
    for (name, out, back) in returns::round_trips() {
        cases.push(workload::Case::new(
            format!("back after {name}"),
            &[out],
            vec![back],
        ));
    }
    for game in [Game::Poe1, Game::Poe2] {
        let parts = real_tree(game)?;
        for case in &cases {
            workload::measure(&parts, case).report(game, &case.name);
        }
    }
    Ok(())
}
