//! Extracts the reference data of the Database page (`data/reference-<game>.json`) from the local
//! game install.

mod art;
mod beasts;
mod bench;
pub(in crate::extract) mod cli;
mod effects;
mod items;
mod kinds;
mod maps;
#[cfg(test)]
mod tests;
mod world;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use pob_core::Game;
use serde_json::{Value, json};

use super::ModText;
use super::keywords::clean_description;
use crate::assets::export::replace_file_atomic;
use crate::assets::game_files::OpenInstall;
use crate::extract::tables::open_pinned_install;
use crate::reference::{ReferenceCategory, ReferenceData, ReferenceEntry, ReferenceFact};

/// The entries of each category.
type Entries = BTreeMap<ReferenceCategory, Vec<ReferenceEntry>>;

/// Writes `reference-<game>.json` and the pictures of its entries into `data_dir` from the pinned
/// local game install. Returns the number of entries of each category.
fn export_reference(
    game: Game,
    pins_path: &Path,
    install_path: &Path,
    data_dir: &Path,
) -> Result<Value, String> {
    let (open, _, client_build) = open_pinned_install(game, pins_path, install_path)?;
    let mut data = extract(&open, client_build)?;
    let assets_dir = data_dir.join("assets").join(game.to_string());
    let missing = art::write(&open, &mut data.entries, &assets_dir)?;
    let text = serde_json::to_string_pretty(&data)
        .map_err(|err| format!("failed to serialize the reference data: {err}"))?;
    let out_path = data_dir.join(format!("reference-{game}.json"));
    replace_file_atomic(&out_path, &format!("{text}\n"))?;
    let counts = data.entries.iter();
    let counts: Vec<_> = counts
        .map(|(category, entries)| (category, entries.len()))
        .collect();
    Ok(json!({
        "game": game,
        "client_build": client_build,
        "entries": counts,
        "missing_art": missing,
    }))
}

fn extract(install: &OpenInstall, client_build: u32) -> Result<ReferenceData, String> {
    let mods = ModText::load(install)?;
    let mut entries = items::extract(install, &mods)?;
    let effects = effects::tables(install, &mods)?;
    for entry in entries.values_mut().flatten() {
        entry.tables.extend(effects.get(&entry.id).cloned());
    }
    if install.game == Game::Poe1 {
        let _ = entries.insert(
            ReferenceCategory::CraftingBench,
            bench::options(install, &mods)?,
        );
        let _ = entries.insert(ReferenceCategory::BeastRecipes, beasts::recipes(install)?);
    }
    entries.append(&mut world::extract(install, &mods)?);
    Ok(ReferenceData {
        game: install.game,
        client_build,
        entries,
    })
}

fn fact(label: &str, value: &str) -> ReferenceFact {
    ReferenceFact {
        label: label.to_owned(),
        value: value.to_owned(),
    }
}

/// The names in one text. A name can have a comma itself, such as `Kalria, The Fallen`.
fn join_names<T: AsRef<str>>(names: &[T]) -> String {
    let names: Vec<_> = names.iter().map(AsRef::as_ref).collect();
    let has_comma = names.iter().any(|name| name.contains(','));
    names.join(if has_comma { "; " } else { ", " })
}

/// The lines of a client text, without the marks of links, colors, and icons. The game fills in
/// `{0}`, for example the number of monsters of an incubator, which depends on the item level.
fn lines(raw: &str) -> Vec<String> {
    // One divination card has a space between a mark and its text.
    let raw = raw.replace("{0} ", "").replace("> {", ">{");
    clean_description(&raw, &BTreeSet::new())
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}
