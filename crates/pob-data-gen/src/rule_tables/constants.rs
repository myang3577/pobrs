//! The hand-written constants of upstream `Modules/Data.lua` (`data-src/<game>/constants.toml`):
//! `data.misc` and `data.highPrecisionMods`.

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::expression::evaluate;
use super::{game_dir, lua_number, read_toml};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ConstantsSource {
    pub(super) misc: BTreeMap<String, MiscValue>,
    /// Decimal places by modifier name and modifier type.
    pub(super) high_precision_mods: BTreeMap<String, BTreeMap<String, u32>>,
}

/// An entry of `data.misc`: a number, or an upstream Lua expression over the game constants.
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum MiscValue {
    Number(f64),
    Expression(String),
}

pub(super) fn read_source(data_src: &Path, game: Game) -> Result<ConstantsSource, String> {
    read_toml(&game_dir(data_src, game).join("constants.toml"))
}

/// The entries of `data.misc` that are numbers in the source. The display lists read only these.
pub(super) fn misc_numbers(data_src: &Path, game: Game) -> Result<BTreeMap<String, f64>, String> {
    Ok(read_source(data_src, game)?
        .misc
        .into_iter()
        .filter_map(|(name, value)| match value {
            MiscValue::Number(number) => Some((name, number)),
            MiscValue::Expression(_) => None,
        })
        .collect())
}

/// Evaluates `data.misc` with the game constants of `misc`, the `Data/Misc.lua` table of the game
/// files as JSON.
pub(super) fn misc_constants(
    source: &BTreeMap<String, MiscValue>,
    misc: &Map<String, Value>,
) -> Result<Map<String, Value>, String> {
    let constant = |table: &str, key: &str| {
        misc.get(table)
            .and_then(|values| values.get(key))
            .and_then(Value::as_f64)
            .ok_or_else(|| format!("Data/Misc.lua has no number data.{table}[\"{key}\"]"))
    };
    source
        .iter()
        .map(|(name, value)| {
            let number = match value {
                MiscValue::Number(number) => *number,
                MiscValue::Expression(text) => {
                    evaluate(text, &constant).map_err(|err| format!("data.misc.{name}: {err}"))?
                }
            };
            Ok((name.clone(), lua_number(number)?))
        })
        .collect()
}

/// A modifier that keeps extra decimal places.
#[derive(Debug, PartialEq, Serialize)]
pub(super) struct HighPrecisionMod<'a> {
    name: &'a str,
    mod_type: &'a str,
    precision: u32,
}

/// `{ [name] = { [mod_type] = precision } }` as a flat list, sorted by name and type.
pub(super) fn high_precision_mods(
    source: &BTreeMap<String, BTreeMap<String, u32>>,
) -> Vec<HighPrecisionMod<'_>> {
    source
        .iter()
        .flat_map(|(name, types)| {
            types
                .iter()
                .map(move |(mod_type, &precision)| HighPrecisionMod {
                    name,
                    mod_type,
                    precision,
                })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn misc_constants_read_the_game_constants() -> Result<(), Box<dyn std::error::Error>> {
        let source: ConstantsSource = toml::from_str(
            r#"
            [misc]
            ServerTickRate = '1 / 0.033'
            ResistFloor = -200
            DamageReductionCap = 'data.characterConstants["maximum_physical_damage_reduction_%"]'

            [high_precision_mods]
            CritChance = { BASE = 2 }
            SupportManaMultiplier = { MORE = 4 }
            "#,
        )?;
        let misc = json!({ "characterConstants": { "maximum_physical_damage_reduction_%": 90 } });
        let misc = misc.as_object().ok_or("not an object")?;
        assert_eq!(
            Value::Object(misc_constants(&source.misc, misc)?),
            json!({ "DamageReductionCap": 90, "ResistFloor": -200, "ServerTickRate": 1.0 / 0.033 })
        );
        assert_eq!(
            serde_json::to_string(&high_precision_mods(&source.high_precision_mods))?,
            r#"[{"name":"CritChance","mod_type":"BASE","precision":2},{"name":"SupportManaMultiplier","mod_type":"MORE","precision":4}]"#
        );
        let missing = json!({ "characterConstants": {} });
        let missing = missing.as_object().ok_or("not an object")?;
        assert!(misc_constants(&source.misc, missing).is_err());
        Ok(())
    }
}
