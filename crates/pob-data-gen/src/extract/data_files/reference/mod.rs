//! Extracts the reference data of the Database page (`data/reference-<game>.json`) from the local
//! game install.

pub(in crate::extract) mod cli;
mod effects;
mod items;
mod kinds;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::path::Path;

use pob_core::Game;
use serde_json::{Value, json};

use super::ModText;
use super::keywords::clean_description;
use crate::assets::export::replace_file_atomic;
use crate::assets::game_files::OpenInstall;
use crate::extract::tables::open_pinned_install;
use crate::reference::ReferenceData;

/// Writes `data/reference-<game>.json` from the pinned local game install, and returns the number
/// of entries of each category.
fn export_reference(
    game: Game,
    pins_path: &Path,
    install_path: &Path,
    out_path: &Path,
) -> Result<Value, String> {
    let (open, _, client_build) = open_pinned_install(game, pins_path, install_path)?;
    let data = extract(&open, client_build)?;
    let text = serde_json::to_string_pretty(&data)
        .map_err(|err| format!("failed to serialize the reference data: {err}"))?;
    replace_file_atomic(out_path, &format!("{text}\n"))?;
    let counts = data.entries.iter();
    let counts: Vec<_> = counts
        .map(|(category, entries)| (category, entries.len()))
        .collect();
    Ok(json!({ "game": game, "client_build": client_build, "entries": counts }))
}

fn extract(install: &OpenInstall, client_build: u32) -> Result<ReferenceData, String> {
    let mods = ModText::load(install)?;
    let mut entries = items::extract(install, &mods)?;
    let effects = effects::tables(install, &mods)?;
    for entry in entries.values_mut().flatten() {
        entry.tables.extend(effects.get(&entry.id).cloned());
    }
    Ok(ReferenceData {
        game: install.game,
        client_build,
        entries,
    })
}

/// The lines of a client text, without the marks of links, colors, and icons. The game fills in
/// `{0}`, for example the number of monsters of an incubator, which depends on the item level.
fn lines(raw: &str) -> Vec<String> {
    clean_description(&raw.replace("{0} ", ""), &BTreeSet::new())
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}
