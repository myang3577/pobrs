//! Session setup for desktop adapter tests.

mod build_view;
mod edit;
mod gems;

use pob_app::GameBundle;
use pob_core::Game;

use crate::Workbench;
pub(crate) use pob_fixtures::DesktopFixture;

pub(crate) fn test_bundle_internal(game: Game) -> Result<GameBundle, Box<dyn std::error::Error>> {
    let fixture = DesktopFixture::new("bundle")?;
    let path = fixture.write_game_data(game, "data")?;
    Ok(GameBundle::load_from_dir(game, &path)?)
}

pub(crate) fn workbench(fixture: &DesktopFixture) -> Workbench {
    Workbench::new(
        fixture.root().join("builds"),
        fixture.root().join("settings.json"),
    )
}
