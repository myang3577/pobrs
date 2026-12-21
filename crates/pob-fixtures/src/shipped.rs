//! Cached loaders for the committed workspace `data/` files in tests.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::TreeNames;

/// Returns the path to the workspace `data/` directory.
#[must_use]
pub fn workspace_data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

fn load_bundle(game: Game) -> Result<GameDataBundle, String> {
    let path = workspace_data_dir().join(format!("game-data-{game}.json"));
    GameDataBundle::from_path(&path)
}

fn load_tree_names(game: Game) -> Result<TreeNames, String> {
    TreeNames::from_dir(game, &workspace_data_dir())
}

/// Returns the committed [`GameDataBundle`] of `game`, loaded once per test binary.
///
/// # Errors
///
/// Returns an error if the workspace bundle file cannot be read or parsed.
pub fn shipped_bundle(game: Game) -> Result<&'static GameDataBundle, String> {
    static POE1: OnceLock<Result<GameDataBundle, String>> = OnceLock::new();
    static POE2: OnceLock<Result<GameDataBundle, String>> = OnceLock::new();
    let slot = match game {
        Game::Poe1 => &POE1,
        Game::Poe2 => &POE2,
    };
    slot.get_or_init(|| load_bundle(game))
        .as_ref()
        .map_err(Clone::clone)
}

/// Returns the merged [`TreeNames`] of every committed passive tree of `game`, loaded once per
/// test binary.
///
/// # Errors
///
/// Returns an error if the workspace tree files cannot be read or parsed.
pub fn shipped_tree_names(game: Game) -> Result<&'static TreeNames, String> {
    static POE1: OnceLock<Result<TreeNames, String>> = OnceLock::new();
    static POE2: OnceLock<Result<TreeNames, String>> = OnceLock::new();
    let slot = match game {
        Game::Poe1 => &POE1,
        Game::Poe2 => &POE2,
    };
    slot.get_or_init(|| load_tree_names(game))
        .as_ref()
        .map_err(Clone::clone)
}

/// Returns the committed bundle and merged tree names of `game`, panicking on failure.
#[must_use]
pub fn shipped_parser_inputs(game: Game) -> (&'static GameDataBundle, &'static TreeNames) {
    let data = shipped_bundle(game).unwrap_or_else(|e| unreachable!("{e}"));
    let trees = shipped_tree_names(game).unwrap_or_else(|e| unreachable!("{e}"));
    (data, trees)
}

/// Builds a minimal [`GameDataBundle`] containing one active spell gem and its granted skill.
///
/// # Errors
///
/// Returns an error if the fixture JSON fails to deserialize.
pub fn synthetic_skill_bundle(
    game: Game,
    id: &str,
    name: &str,
    tags: &[&str],
) -> Result<GameDataBundle, serde_json::Error> {
    let game_key = match game {
        Game::Poe1 => "poe1",
        Game::Poe2 => "poe2",
    };
    serde_json::from_value(crate::complete_game_data(serde_json::json!({
        "game": game_key,
        "upstream_commit": "test",
        "gems": [{
            "id": format!("G/{id}"),
            "name": name,
            "granted_effect_id": id,
            "secondary_granted_effect_id": null,
            "additional_granted_effect_ids": [],
            "tags": tags,
            "req_str": 0, "req_dex": 0, "req_int": 0,
            "natural_max_level": 20, "is_support": false
        }],
        "skills": [{
            "id": id, "name": name, "is_support": false,
            "cast_time": 1.0, "base_effectiveness": null, "incremental_effectiveness": null,
            "damage_effectiveness": null, "skill_types": ["Spell"],
            "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
            "quality_stats": [], "alt_quality_stats": [], "levels": [],
            "stat_sets": [{
                "label": null, "base_flags": [], "stat_keys": [], "constant_stats": [],
                "stat_map": {}, "levels": []
            }]
        }]
    })))
}
