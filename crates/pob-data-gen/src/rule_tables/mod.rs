//! Builds the hand-written rule tables from `data-src/<game>/`, which pobrs owns: the
//! configuration options, the display lists, the hand-written constants, the weapon types, and the
//! small maps of items and jewels. The files derive from upstream Path of Building files (MIT, see
//! `data-src/README.md`). A sync ports the upstream changes into them by hand. The constants file
//! adds the hand-written constants to the constants of the game files.

mod config_options;
mod constants;
mod constants_file;
mod display;
mod expression;
mod items;
mod jewels;
mod mod_pools;
mod rare_like;
mod weapon_types;

#[cfg(feature = "game-files")]
pub(crate) use jewels::encode_legion_source;

use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Number, Value, json};

use crate::assets::export::replace_file_atomic;
use crate::extract::cli::parse_game;
use crate::extract::pins::{game_pin, parse_pins};
use crate::game_data::{GemDef, PantheonDef};

pub(crate) use items::{DropOnly, read_drop_only};

/// The folder of the rule tables of `game` in `data_src`.
pub(crate) fn game_dir(data_src: &Path, game: Game) -> PathBuf {
    data_src.join(game.as_str())
}

pub(crate) fn read_text(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|err| format!("failed to read {}: {err}", path.display()))
}

pub(crate) fn read_toml<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    toml::from_str(&read_text(path)?).map_err(|err| format!("invalid {}: {err}", path.display()))
}

pub(crate) fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    serde_json::from_str(&read_text(path)?)
        .map_err(|err| format!("invalid {}: {err}", path.display()))
}

/// A JSON number as Lua writes it: an integral value without a fraction.
pub(crate) fn lua_number(value: f64) -> Result<Value, String> {
    // Integral values up to 2^53 convert to `i64` without loss.
    const EXACT_INTEGER: f64 = 9_007_199_254_740_992.0;
    if value.fract() == 0.0 && value.abs() <= EXACT_INTEGER {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the value is an exact integer"
        )]
        return Ok(Value::from(value as i64));
    }
    Number::from_f64(value)
        .map(Value::Number)
        .ok_or_else(|| format!("{value} is not a finite number"))
}

/// Writes `data` with sorted keys, as the other merges of the game data bundle do.
pub(crate) fn write_sorted(path: &Path, mut data: Value) -> Result<(), String> {
    data.sort_all_objects();
    let text = serde_json::to_string(&data)
        .map_err(|err| format!("failed to serialize {}: {err}", path.display()))?;
    replace_file_atomic(path, &text)
}

pub(crate) fn read_object(path: &Path) -> Result<Map<String, Value>, String> {
    match read_json(path)? {
        Value::Object(object) => Ok(object),
        _ => Err(format!("{} is not a JSON object", path.display())),
    }
}

/// Builds the rule tables of the game data bundle from `data-src` and writes them into the
/// bundle. `mods` is the modifier pool file of `prepare-extracted-mods`, and `extracted` the folder
/// of `prepare-extracted-data-files`. Its `misc` table gives the `PoE` 2 jewel radii, and its
/// `pantheons` table gives the `PoE` 1 pantheon gods and their configuration choices.
fn merge_rule_tables(
    game: Game,
    data_src: &Path,
    [mods, extracted, data_path]: [&Path; 3],
) -> Result<Value, String> {
    let dir = game_dir(data_src, game);
    let mut bundle = read_object(data_path)?;
    let gems = bundle
        .get("gems")
        .map(Vec::<GemDef>::deserialize)
        .ok_or_else(|| format!("{} has no gems", data_path.display()))?
        .map_err(|err| format!("invalid gems in {}: {err}", data_path.display()))?;
    let pantheons: Vec<PantheonDef> = match game {
        Game::Poe1 => read_json(&extracted.join("pantheons.json"))?,
        Game::Poe2 => Vec::new(),
    };
    let config_options = config_options::read(&dir, &gems, &pantheons)?;
    let summary = json!({ "config_sections": config_options.len() });
    bundle.insert("config_options".to_owned(), Value::Array(config_options));
    if game == Game::Poe1 {
        bundle.insert("pantheons".to_owned(), json!(pantheons));
    }
    let bases = bundle
        .get("bases")
        .ok_or_else(|| format!("{} has no bases", data_path.display()))?;
    let weapon_types = weapon_types::weapon_types(&dir, bases)?;
    bundle.insert("weapon_types".to_owned(), weapon_types);
    let abyss_notable_names = match game {
        Game::Poe1 => {
            items::merge_poe1(&dir, mods, &mut bundle)?;
            bundle.insert("timeless_index".to_owned(), jewels::timeless_index(&dir)?);
            jewels::abyss_notable_names(&dir)?
        }
        Game::Poe2 => {
            bundle.insert("renamed_bases".to_owned(), items::renamed_bases(&dir)?);
            let misc = extracted.join("misc.json");
            bundle.insert("jewel_radii".to_owned(), jewels::jewel_radii(&dir, &misc)?);
            // Only PoE 1 has Abyss jewels.
            Map::new()
        }
    };
    bundle.insert(
        "legion".to_owned(),
        jewels::legion(&dir, abyss_notable_names)?,
    );
    write_sorted(data_path, Value::Object(bundle))?;
    Ok(summary)
}

/// Dispatches the rule table commands. Returns `None` when `args` is not one of them.
#[must_use]
pub fn dispatch_rule_tables_cli(args: &[String]) -> Option<Result<Value, String>> {
    let path = Path::new;
    match args {
        [cmd, game, pins, data_src, out] if cmd == "export-display" => {
            Some(parse_game(game).and_then(|game| {
                let pins = parse_pins(&read_text(path(pins))?)?;
                let commit = &game_pin(&pins, game)?.commit;
                display::export(game, commit, path(data_src), path(out))
            }))
        }
        [cmd, game, pins, install, data_src, out] if cmd == "export-constants" => {
            Some(parse_game(game).and_then(|game| {
                let pins = parse_pins(&read_text(path(pins))?)?;
                let pin = game_pin(&pins, game)?;
                constants_file::export(game, pin, [path(install), path(data_src), path(out)])
            }))
        }
        [cmd, game, data_src, mods, extracted, data] if cmd == "merge-rule-tables" => {
            Some(parse_game(game).and_then(|game| {
                merge_rule_tables(
                    game,
                    path(data_src),
                    [path(mods), path(extracted), path(data)],
                )
            }))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
