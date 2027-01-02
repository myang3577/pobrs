//! Builds the item tables of the game data bundle from the extracted game tables and
//! `data-src/<game>/`: the item affixes, the value rules of modifier lines, the `PoE` 2 stat order
//! of unique modifier lines, and the `PoE` 2 weapon and equipment skills.

mod affixes;
mod craft_sources;
mod melee_skills;
mod planner_order;
mod spawn_weights;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use self::affixes::{Pools, SourceMod, item_affixes, pool};
use self::craft_sources::{CraftInputs, craft_sources};
use self::melee_skills::{DisplayGems, MeleeGems, display_mods, melee_skills};
use self::planner_order::planner_mod_order;
use crate::extract::cli::parse_game;
use crate::game_data::GemDef;
use crate::rule_tables::{game_dir, read_json, read_object, read_toml, write_sorted};

/// The modifier file of `prepare-extracted-mods`.
#[derive(Deserialize)]
struct ExtractedMods {
    pools: Pools,
    /// The value rules of modifier lines, in the shape of the bundle.
    scalability: Value,
}

fn read_extracted<T: DeserializeOwned>(extracted_dir: &Path, table: &str) -> Result<T, String> {
    read_json(&extracted_dir.join(format!("{table}.json")))
}

/// The inputs of the crafting sources: the extracted essences and Liquid Emotions, and the
/// drop-only modifiers of `data-src`.
fn craft_inputs(game: Game, data_src: &Path, extracted_dir: &Path) -> Result<CraftInputs, String> {
    Ok(CraftInputs {
        essences: read_extracted(extracted_dir, "essence")?,
        drop_only: match game {
            Game::Poe1 => Some(read_toml(&game_dir(data_src, game).join("drop_only.toml"))?),
            Game::Poe2 => None,
        },
        emotions: match game {
            Game::Poe1 => BTreeMap::new(),
            Game::Poe2 => read_extracted(extracted_dir, "liquid_emotions")?,
        },
    })
}

fn to_value(table: &impl serde::Serialize) -> Result<Value, String> {
    serde_json::to_value(table).map_err(|err| format!("failed to encode table: {err}"))
}

/// Writes `item_affixes`, `mod_scalability`, and the `PoE` 2 `planner_mod_order` and
/// `spawn_weights` into the bundle.
fn merge_item_affixes(
    game: Game,
    data_src: &Path,
    [mods_path, extracted_dir, bundle_path]: [&Path; 3],
) -> Result<Value, String> {
    let mods: ExtractedMods = read_json(mods_path)?;
    let master_mods: Vec<SourceMod> = match game {
        Game::Poe1 => read_extracted(extracted_dir, "master_mods")?,
        Game::Poe2 => Vec::new(),
    };
    let sources = craft_sources(
        game,
        &mods.pools,
        &craft_inputs(game, data_src, extracted_dir)?,
    )?;
    let affixes = item_affixes(game, &mods.pools, &master_mods, &sources)?;
    let summary = json!({ "game": game, "affix_count": affixes.len() });
    let mut bundle = read_object(bundle_path)?;
    bundle.insert("item_affixes".to_owned(), Value::Array(affixes));
    bundle.insert("mod_scalability".to_owned(), mods.scalability);
    if game == Game::Poe2 {
        let order = planner_mod_order(pool(&mods.pools, "ModItemExclusive")?)?;
        bundle.insert("planner_mod_order".to_owned(), order);
        if let Some(weights) = spawn_weights::read(data_src)? {
            bundle.insert("spawn_weights".to_owned(), to_value(&weights)?);
        }
    }
    write_sorted(bundle_path, Value::Object(bundle))?;
    Ok(summary)
}

/// Writes the `PoE` 2 `character_melee_skills` and `character_skill_display_mods` into the
/// bundle. They resolve the gems of the bundle.
fn merge_melee_skills(extracted_dir: &Path, bundle_path: &Path) -> Result<Value, String> {
    let mut bundle = read_object(bundle_path)?;
    let gems = bundle_gems(&bundle, bundle_path)?;
    let melee: MeleeGems = read_extracted(extracted_dir, "character_melee_skills")?;
    let display: DisplayGems = read_extracted(extracted_dir, "character_skill_display_mods")?;
    let melee = melee_skills(&gems, &melee)?;
    let display = display_mods(&gems, &display)?;
    let summary = json!({ "weapon_classes": melee.len(), "display_item_types": display.len() });
    bundle.insert("character_melee_skills".to_owned(), to_value(&melee)?);
    bundle.insert(
        "character_skill_display_mods".to_owned(),
        to_value(&display)?,
    );
    write_sorted(bundle_path, Value::Object(bundle))?;
    Ok(summary)
}

fn bundle_gems(bundle: &Map<String, Value>, path: &Path) -> Result<Vec<GemDef>, String> {
    bundle
        .get("gems")
        .map(Vec::<GemDef>::deserialize)
        .ok_or_else(|| format!("{} has no gems", path.display()))?
        .map_err(|err| format!("invalid gems in {}: {err}", path.display()))
}

/// Dispatches `merge-item-affixes`, `merge-melee-skills`, and `update-spawn-weights`. Returns
/// `None` for any other command.
#[must_use]
pub fn dispatch_item_tables_cli(args: &[String]) -> Option<Result<Value, String>> {
    let path = Path::new;
    match args {
        [cmd, game, data_src, mods, extracted, bundle] if cmd == "merge-item-affixes" => {
            Some(parse_game(game).and_then(|game| {
                merge_item_affixes(
                    game,
                    path(data_src),
                    [path(mods), path(extracted), path(bundle)],
                )
            }))
        }
        [cmd, extracted, bundle] if cmd == "merge-melee-skills" => {
            Some(merge_melee_skills(path(extracted), path(bundle)))
        }
        [cmd, source, version, bundle, data_src] if cmd == "update-spawn-weights" => Some(
            spawn_weights::update(path(source), version, path(bundle), path(data_src)),
        ),
        _ => None,
    }
}
