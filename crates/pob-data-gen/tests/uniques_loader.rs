//! Tests for the `uniques` table of a game data bundle.

use pob_data_gen::game_data::GameDataBundle;
use serde_json::json;

#[test]
fn bundle_holds_its_uniques() -> Result<(), serde_json::Error> {
    let with: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "abc", "bases": [], "gems": [], "skills": [],
        "uniques": [{"name": "A", "base_name": "B", "item_type": "Ring", "raw": "Rarity: UNIQUE\nA\nB"}],
    })))?;
    assert_eq!(with.uniques.len(), 1);
    Ok(())
}
