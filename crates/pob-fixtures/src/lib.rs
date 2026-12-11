//! Test data that the tests of several crates share.

use std::fs;
use std::io;
use std::path::Path;

use pob_core::Game;
use pob_data_gen::game_data::TimelessLuts;
use serde_json::{Value, json};

/// Adds an empty table to the game data JSON `tables` for each table that it lacks.
#[must_use]
pub fn complete_game_data(tables: Value) -> Value {
    let mut data = json!({
        "bases": [], "gems": [], "skills": [], "minions": {}, "uniques": [], "item_affixes": [],
        "legion": {"nodes": [], "additions": [], "abyss_notable_names": {}},
    });
    if let (Value::Object(data), Value::Object(tables)) = (&mut data, tables) {
        data.extend(tables);
    }
    data
}

/// Writes the data files of `game` that a data directory needs besides its trees and game data.
///
/// # Errors
///
/// Returns an error when a file cannot be written.
pub fn write_data_files(game: Game, data_dir: &Path) -> io::Result<()> {
    if game == Game::Poe1 {
        write_timeless_tables(data_dir)?;
    }
    Ok(())
}

/// Writes an empty file for every timeless jewel lookup table, so that a `PoE` 1 bundle in
/// `data_dir` loads.
///
/// # Errors
///
/// Returns an error when a file cannot be written.
pub fn write_timeless_tables(data_dir: &Path) -> io::Result<()> {
    let dir = data_dir.join("timeless");
    fs::create_dir_all(&dir)?;
    for name in TimelessLuts::table_names() {
        fs::write(dir.join(format!("{name}.bin")), [])?;
    }
    Ok(())
}
