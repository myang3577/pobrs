//! Generates `data/crafting-<game>.json` from the local game install. The game data bundle in the
//! same directory holds the modifiers that the crafting rules refer to.

mod bench;
pub(in crate::extract) mod cli;
mod client;
mod currencies;
mod delve;
mod desecration;
mod essences;
mod harvest;
mod modifiers;
#[cfg(test)]
mod tests;
mod validate;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use pob_core::Game;
use serde::Serialize;

use self::client::{Client, Items};
use self::currencies::{Currencies, LeftOut};
use self::modifiers::Modifiers;
use super::keywords::cleanup::plain_text;
use crate::assets::export::replace_file_atomic;
use crate::crafting::{CraftingData, mod_id};
use crate::extract::tables::open_pinned_install;
use crate::game_data::{AffixSource, GameDataBundle};

/// Export summary printed to stdout by `export-crafting`.
#[derive(Debug, Serialize)]
struct CraftingSummary {
    game: Game,
    client_build: u32,
    /// Number of entries of each list.
    counts: BTreeMap<&'static str, usize>,
    /// Essences with modifiers that the bundle has no affix for, with the reason.
    without_affix: BTreeMap<String, &'static str>,
    /// Names of the currency items that no list has, by action. A new crafting currency of a game
    /// patch shows up here.
    left_out: BTreeMap<String, BTreeSet<String>>,
}

/// Extracts, validates, and writes the crafting rules of `game` into `data_dir`.
fn export_crafting(
    game: Game,
    pins_path: &Path,
    install_path: &Path,
    data_dir: &Path,
) -> Result<CraftingSummary, String> {
    let bundle = GameDataBundle::from_path(&data_dir.join(format!("game-data-{game}.json")))?;
    let (open, _, client_build) = open_pinned_install(game, pins_path, install_path)?;
    let client = Client {
        files: &open.files,
        schema: &open.schema,
        game,
    };
    let modifiers = Modifiers::load(&client)?;
    let (data, left_out) = extract(&client, client_build, &modifiers, &bundle)?;
    let without_affix = validate::validate(&client, &data, &modifiers, &bundle)?;
    let json = serde_json::to_string(&data)
        .map_err(|err| format!("failed to encode the crafting rules: {err}"))?;
    replace_file_atomic(
        &data_dir.join(CraftingData::file_name(game)),
        &format!("{json}\n"),
    )?;
    Ok(CraftingSummary {
        game,
        client_build,
        counts: counts(&data),
        without_affix,
        left_out,
    })
}

fn extract(
    client: &Client<'_>,
    client_build: u32,
    modifiers: &Modifiers,
    bundle: &GameDataBundle,
) -> Result<(CraftingData, BTreeMap<String, BTreeSet<String>>), String> {
    let items = Items::load(client)?;
    let Currencies { exported, left_out } = currencies::extract(client, &items)?;
    let mut data = CraftingData {
        game: client.game,
        client_build,
        rarities: modifiers::rarity_limits(client)?,
        mods: BTreeMap::new(),
        currencies: exported,
        essences: essences::extract(client, &items)?,
        fossils: Vec::new(),
        resonators: Vec::new(),
        harvest: Vec::new(),
        bench: Vec::new(),
        omens: Vec::new(),
        bones: Vec::new(),
    };
    match client.game {
        Game::Poe1 => {
            data.fossils = delve::fossils(client, &items)?;
            data.resonators = delve::resonators(client, &items)?;
            data.harvest = harvest::extract(client, &items)?;
            data.bench = bench::extract(client, &items)?;
        }
        Game::Poe2 => {
            data.omens = desecration::omens(client, &items)?;
            data.bones = desecration::bones(client, &items)?;
        }
    }
    data.mods = {
        let mut ids = crafted_mod_ids(&data);
        // The ID of a bench affix is a number. The bench options name their modifiers.
        ids.extend(
            bundle
                .item_affixes
                .iter()
                .filter(|affix| affix.source != AffixSource::Master)
                .map(|affix| mod_id(&affix.id)),
        );
        modifiers.facts(&ids)?
    };
    let left_out = left_out_names(&data, left_out);
    Ok((data, left_out))
}

/// The names of the currency items that are in no list of `data`, by action.
fn left_out_names(
    data: &CraftingData,
    left_out: Vec<LeftOut>,
) -> BTreeMap<String, BTreeSet<String>> {
    let essences = data.essences.iter().map(|essence| &essence.base_id);
    let omens = data.omens.iter().map(|omen| &omen.base_id);
    let bones = data.bones.iter().map(|bone| &bone.base_id);
    let exported: BTreeSet<&String> = essences.chain(omens).chain(bones).collect();
    let mut names: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for item in left_out {
        if !exported.contains(&item.base_id) {
            names.entry(item.action).or_default().insert(item.name);
        }
    }
    names
}

/// The modifiers that the essences, fossils, and bench options name.
fn crafted_mod_ids(data: &CraftingData) -> BTreeSet<&str> {
    let essences = data
        .essences
        .iter()
        .flat_map(|essence| &essence.outcomes)
        .flat_map(|outcome| &outcome.mods)
        .map(|(id, _)| id);
    let fossils = data
        .fossils
        .iter()
        .flat_map(|fossil| fossil.added_mods.iter().chain(&fossil.forced_mods));
    let bench = data.bench.iter().map(|option| &option.mod_id);
    essences
        .chain(fossils)
        .chain(bench)
        .map(String::as_str)
        .collect()
}

fn counts(data: &CraftingData) -> BTreeMap<&'static str, usize> {
    BTreeMap::from([
        ("mods", data.mods.len()),
        ("currencies", data.currencies.len()),
        ("essences", data.essences.len()),
        ("fossils", data.fossils.len()),
        ("resonators", data.resonators.len()),
        ("harvest", data.harvest.len()),
        ("bench", data.bench.len()),
        ("omens", data.omens.len()),
        ("bones", data.bones.len()),
    ])
}
