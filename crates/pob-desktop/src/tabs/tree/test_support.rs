//! Fixtures of the Tree tab tests.

use std::error::Error;

use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;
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
