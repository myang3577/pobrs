//! Helpers that write fixture data files and timeless lookup tables to disk.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use pob_core::Game;
use pob_data_gen::game_data::TimelessLuts;
use serde_json::{Value, json};

use crate::{constants_value, display_json, keywords};

/// Writes the data files of `game` that a data directory needs besides its trees and game data.
///
/// # Errors
///
/// Returns an error when a file cannot be written.
pub fn write_data_files(game: Game, data_dir: &Path) -> io::Result<()> {
    fs::write(
        data_dir.join(format!("constants-{game}.json")),
        constants_value(game)?.to_string(),
    )?;
    fs::write(
        data_dir.join(format!("display-{game}.json")),
        display_json(game)?.to_string(),
    )?;
    fs::write(
        data_dir.join(format!("keywords-{game}.json")),
        keywords::keywords_json(game)?.to_string(),
    )?;
    let mut reference: Value = serde_json::from_str(include_str!("reference.json"))?;
    reference["game"] = json!(game);
    fs::write(
        data_dir.join(format!("reference-{game}.json")),
        reference.to_string(),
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
