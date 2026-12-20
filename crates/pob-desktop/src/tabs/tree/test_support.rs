//! Fixtures of the Tree tab tests.

use std::error::Error;
use std::path::Path;

use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;
use pob_fixtures::DesktopFixture;
use pob_session::Sessions;
use pob_session::bundled_data::development_data_dir;
use pob_tree_model::art::TreeArt;
use serde_json::json;

/// The tree version of the art fixtures.
pub(crate) const VERSION: &str = "3_30";

/// The art of a manifest with one 4 by 4 sprite sheet, `sheet.png`, that is not loaded.
pub(crate) fn one_image_art() -> Result<TreeArt, Box<dyn Error>> {
    let manifest: GameAssetManifest = serde_json::from_value(json!({
        "game": Game::Poe1,
        "upstream_commit": "test",
        "trees": {VERSION: {
            "sprites": {"normalActive": {"a": {"sheet": "sheet.png", "x": 0, "y": 0, "w": 4, "h": 4}}},
            "images": {},
        }},
        "ui_icons": {},
        "ascendancy_portraits": {},
    }))?;
    TreeArt::new(&manifest, VERSION).ok_or_else(|| "the fixture has no art of VERSION".into())
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Sessions in `fixture` with the `PoE` 1 test tree and a copy of the committed `PoE` 1 tree
/// art.
pub(crate) fn sessions_with_art(fixture: &DesktopFixture) -> Result<Sessions, Box<dyn Error>> {
    let data = fixture.write_game_data(Game::Poe1, "data")?;
    let art = development_data_dir().join("assets/poe1");
    let copy = data.join("assets/poe1");
    copy_dir(&art.join("tree"), &copy.join("tree"))?;
    std::fs::copy(art.join("manifest.json"), copy.join("manifest.json"))?;
    let sessions = Sessions::new(
        fixture.root().join("builds"),
        fixture.root().join("settings.json"),
    );
    sessions.load_game_data(&Ok(data));
    Ok(sessions)
}
