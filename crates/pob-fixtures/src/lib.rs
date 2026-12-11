//! Test data that the tests of several crates share.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use pob_core::Game;
use pob_data_gen::constants::{GameConstants, Poe1Constants, Poe2Constants};
use pob_data_gen::game_data::TimelessLuts;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// Returns the JSON of all constants that the engine of `game` reads. The values are those of
/// upstream, but the monster tables are flat and the skill stat map is empty.
const fn constants_json(game: Game) -> &'static str {
    match game {
        Game::Poe1 => include_str!("constants-poe1.json"),
        Game::Poe2 => include_str!("constants-poe2.json"),
    }
}

/// Adds the fields of `overrides` to `base`, and replaces the values that `base` has.
fn merge(base: &mut Value, overrides: Value) {
    match (base, overrides) {
        (Value::Object(base), Value::Object(overrides)) => {
            for (key, value) in overrides {
                merge(base.entry(key).or_insert(Value::Null), value);
            }
        }
        (base, overrides) => *base = overrides,
    }
}

fn load_constants<T: DeserializeOwned>(
    game: Game,
    overrides: Value,
) -> Result<T, serde_json::Error> {
    let mut constants = serde_json::from_str(constants_json(game))?;
    merge(&mut constants, overrides);
    serde_json::from_value(constants)
}

/// Returns a complete set of constants of `game`.
///
/// # Errors
///
/// Returns an error when the fixture lacks a constant.
pub fn constants(game: Game) -> Result<GameConstants, serde_json::Error> {
    constants_with(game, json!({}))
}

/// Returns a complete set of constants of `game` with the values of the JSON object `overrides`.
///
/// # Errors
///
/// Returns an error when a value of `overrides` has the wrong type.
pub fn constants_with(game: Game, overrides: Value) -> Result<GameConstants, serde_json::Error> {
    Ok(match game {
        Game::Poe1 => GameConstants::Poe1(Box::new(poe1_constants_with(overrides)?)),
        Game::Poe2 => GameConstants::Poe2(Box::new(poe2_constants_with(overrides)?)),
    })
}

/// Returns a complete set of `PoE` 1 constants.
///
/// # Errors
///
/// Returns an error when the fixture lacks a constant.
pub fn poe1_constants() -> Result<Poe1Constants, serde_json::Error> {
    poe1_constants_with(json!({}))
}

/// Returns a complete set of `PoE` 1 constants with the values of the JSON object `overrides`.
///
/// # Errors
///
/// Returns an error when a value of `overrides` has the wrong type.
pub fn poe1_constants_with(overrides: Value) -> Result<Poe1Constants, serde_json::Error> {
    load_constants(Game::Poe1, overrides)
}

/// Returns a complete set of `PoE` 2 constants.
///
/// # Errors
///
/// Returns an error when the fixture lacks a constant.
pub fn poe2_constants() -> Result<Poe2Constants, serde_json::Error> {
    poe2_constants_with(json!({}))
}

/// Returns a complete set of `PoE` 2 constants with the values of the JSON object `overrides`.
///
/// # Errors
///
/// Returns an error when a value of `overrides` has the wrong type.
pub fn poe2_constants_with(overrides: Value) -> Result<Poe2Constants, serde_json::Error> {
    load_constants(Game::Poe2, overrides)
}

/// Adds a table to the game data JSON `tables` for each table that it lacks: the Legion table with
/// one passive, the `PoE` 1 tattoos with one entry, and the other tables empty. Also completes each
/// skill and minion of `tables`.
#[must_use]
pub fn complete_game_data(tables: Value) -> Value {
    let mut data = json!({
        "bases": [], "gems": [], "skills": [], "minions": {}, "uniques": [], "item_affixes": [],
        "mod_scalability": {},
        "legion": {
            "nodes": [{"id": "vaal_keystone_1", "name": "Divine Flesh",
                "stat_lines": ["All Damage taken bypasses Energy Shield",
                    "50% of Elemental Damage taken as Chaos Damage",
                    "+5% to maximum Chaos Resistance"],
                "sorted_stats": ["keystone_divine_flesh"],
                "stats": [{"key": "keystone_divine_flesh", "index": 1, "min": 1, "max": 1,
                    "fmt": "d"}]}],
            "additions": [], "abyss_notable_names": {},
        },
    });
    if tables["game"] == "poe1" {
        data["tattoos"] = json!([{"name": "Acrobatics", "icon": "icon.png",
            "active_effect_image": "effect.png", "stats": ["Acrobatics"],
            "target_type": "Keystone", "target_value": "", "min_connected": 0, "legacy": false}]);
    }
    if let (Value::Object(data), Value::Object(tables)) = (&mut data, tables) {
        data.extend(tables);
    }
    for skill in data["skills"].as_array_mut().into_iter().flatten() {
        *skill = complete_skill(skill.take());
    }
    if data["game"] == "poe2" {
        for minion in data["minions"].as_object_mut().into_iter().flatten() {
            complete_minion(minion.1);
        }
    }
    data
}

/// Returns the skill JSON `skill` with the fields that only a few skills use.
#[must_use]
pub fn complete_skill(mut skill: Value) -> Value {
    add_missing(
        &mut skill,
        json!({
            "gem_families": [], "minion_skill_types": [], "ignore_minion_types": false, "minion_uses": [],
            "minion_has_item_set": false,
        }),
    );
    skill
}

/// Adds to the `PoE` 2 minion JSON `minion` the stats of a spectre and of a companion.
fn complete_minion(minion: &mut Value) {
    add_missing(
        minion,
        json!({
            "spectre_reservation": 0,
            "companion": { "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0,
                "chaos_resist": 0, "reservation": 0 },
        }),
    );
}

fn add_missing(entry: &mut Value, fields: Value) {
    if let (Value::Object(entry), Value::Object(fields)) = (entry, fields) {
        for (name, value) in fields {
            entry.entry(name).or_insert(value);
        }
    }
}

/// Writes the data files of `game` that a data directory needs besides its trees and game data.
///
/// # Errors
///
/// Returns an error when a file cannot be written.
pub fn write_data_files(game: Game, data_dir: &Path) -> io::Result<()> {
    fs::write(
        data_dir.join(format!("constants-{game}.json")),
        constants_json(game),
    )?;
    if game == Game::Poe1 {
        write_timeless_tables(data_dir)?;
    }
    Ok(())
}

/// Writes an empty timeless jewel lookup table for every jewel type, so that a `PoE` 1 bundle in
/// `data_dir` loads.
///
/// # Errors
///
/// Returns an error when a file cannot be written.
pub fn write_timeless_tables(data_dir: &Path) -> io::Result<()> {
    let dir = data_dir.join("timeless");
    fs::create_dir_all(&dir)?;
    for file in TimelessLuts::table_files() {
        write_timeless_table(&dir.join(file), &[])?;
    }
    Ok(())
}

/// Writes the timeless jewel lookup table file `path` with the inflated contents `table`.
///
/// # Errors
///
/// Returns an error when the file cannot be written.
pub fn write_timeless_table(path: &Path, table: &[u8]) -> io::Result<()> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(table)?;
    fs::write(path, encoder.finish()?)
}
