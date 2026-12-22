//! The timeless jewel kinds of the committed game data, for test bundles.

use std::sync::OnceLock;

use pob_core::Game;
use serde::Deserialize;
use serde_json::Value;

use crate::shipped::workspace_data_dir;

#[derive(Deserialize)]
struct Tables {
    timeless_jewel_types: Value,
}

fn load(game: Game) -> Value {
    let path = workspace_data_dir().join(format!("game-data-{game}.json"));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| unreachable!("{} is readable: {err}", path.display()));
    serde_json::from_str::<Tables>(&text)
        .unwrap_or_else(|err| unreachable!("{} has timeless jewel types: {err}", path.display()))
        .timeless_jewel_types
}

/// The committed `timeless_jewel_types` table of `game`.
#[must_use]
pub fn timeless_jewel_types(game: Game) -> Value {
    static POE1: OnceLock<Value> = OnceLock::new();
    static POE2: OnceLock<Value> = OnceLock::new();
    let slot = match game {
        Game::Poe1 => &POE1,
        Game::Poe2 => &POE2,
    };
    slot.get_or_init(|| load(game)).clone()
}
