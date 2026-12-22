//! The `PoE` 1 pantheon gods of a game data bundle.

use std::path::Path;

use pob_data_gen::game_data::{GameDataBundle, PantheonDef};
use serde_json::json;

/// The ids that builds save as `pantheonMajorGod` and `pantheonMinorGod`, with the kind and the
/// soul name that upstream `ConfigOptions.lua` shows for them.
const SAVED_GODS: [(&str, bool, &str); 12] = [
    ("TheBrineKing", true, "Soul of the Brine King"),
    ("Lunaris", true, "Soul of Lunaris"),
    ("Solaris", true, "Soul of Solaris"),
    ("Arakaali", true, "Soul of Arakaali"),
    ("Gruthkul", false, "Soul of Gruthkul"),
    ("Yugul", false, "Soul of Yugul"),
    ("Abberath", false, "Soul of Abberath"),
    ("Tukohama", false, "Soul of Tukohama"),
    ("Garukhan", false, "Soul of Garukhan"),
    ("Ralakesh", false, "Soul of Ralakesh"),
    ("Ryslatha", false, "Soul of Ryslatha"),
    ("Shakari", false, "Soul of Shakari"),
];

#[test]
fn saved_pantheon_ids_name_the_same_gods_in_the_committed_data() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/game-data-poe1.json");
    let data = GameDataBundle::from_path(&path)?;
    assert_eq!(data.pantheons.len(), SAVED_GODS.len());
    for (id, major, name) in SAVED_GODS {
        let god = data.pantheon(id).ok_or(id)?;
        assert_eq!((god.major, god.name()), (major, name), "{id}");
        assert!(god.souls.iter().all(|soul| !soul.lines.is_empty()), "{id}");
    }
    Ok(())
}

/// Loads a `PoE` 1 bundle with the pantheon gods `gods`.
fn load_gods(gods: &serde_json::Value) -> Result<GameDataBundle, String> {
    let tables = json!({"game": "poe1", "upstream_commit": "test", "pantheons": gods});
    serde_json::from_value(pob_fixtures::complete_game_data(tables)).map_err(|err| err.to_string())
}

#[test]
fn rejects_duplicate_gods_and_gods_without_souls() -> Result<(), String> {
    let soul = json!({"name": "Soul of Yugul", "lines": ["50% chance to Reflect Hexes"]});
    let god = |souls| json!({"id": "Yugul", "major": false, "souls": souls});
    let data = load_gods(&json!([god(json!([soul]))]))?;
    assert_eq!(
        data.pantheon("Yugul").map(PantheonDef::name),
        Some("Soul of Yugul")
    );
    assert_eq!(data.pantheon("Lunaris"), None);

    let error = load_gods(&json!([god(json!([soul])), god(json!([soul]))])).err();
    assert!(error.is_some_and(|error| error.contains("duplicate pantheon god Yugul")));
    let error = load_gods(&json!([god(json!([]))])).err();
    assert!(error.is_some_and(|error| error.contains("pantheon god Yugul has no soul")));
    Ok(())
}
