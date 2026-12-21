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
