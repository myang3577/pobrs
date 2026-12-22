//! Writes `constants-<game>.json`: the constants and per-level tables of the game files (upstream
//! `Data/Misc.lua`), the character classes of the client `Characters` table, the skill stat map of
//! `data-src/<game>/skill_stat_map.json`, and the hand-written constants of
//! `data-src/<game>/constants.toml`.

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;
use serde::Serialize;
use serde_json::value::RawValue;
use serde_json::{Map, Value, json};

use super::constants::{
    ConstantsSource, HighPrecisionMod, high_precision_mods, misc_constants, read_source,
};
use crate::assets::export::replace_file_atomic;
use crate::assets::game_files::GameInstall;
use crate::constants::{CharacterClass, Poe1Constants, Poe2Constants};
use crate::extract::pins::{ExtractedTable, Pin};
use crate::extract::{MapLevels, Misc, StatMap, extract_characters, extract_misc, format_general};

/// The constants file. Each game-file number has the text of `%.17g`, which keeps every bit of
/// the `f64`.
#[derive(Serialize)]
struct ConstantsFile<'a> {
    character_constants: BTreeMap<&'a str, Box<RawValue>>,
    characters: &'a [CharacterClass],
    game: Game,
    game_constants: BTreeMap<&'a str, Box<RawValue>>,
    gold_respec_prices: Vec<Box<RawValue>>,
    /// Only `PoE` 2 has the Inevitable Critical passive.
    #[serde(skip_serializing_if = "Option::is_none")]
    inevitable_crit_damage_bonus_per_reroll: Option<Box<RawValue>>,
    /// Only the `PoE` 1 engine reads the monster multipliers by map level.
    #[serde(skip_serializing_if = "Option::is_none")]
    map_level_multipliers: Option<BTreeMap<&'static str, BTreeMap<u32, Box<RawValue>>>>,
    monster_constants: BTreeMap<&'a str, Box<RawValue>>,
    monster_tables: BTreeMap<&'a str, Vec<Box<RawValue>>>,
    skill_stat_map: &'a RawValue,
    upstream_commit: &'a str,
    misc_constants: Map<String, Value>,
    high_precision_mods: Vec<HighPrecisionMod<'a>>,
}

/// `string.format("%.17g", value)`.
fn exact_number(value: f64) -> Result<Box<RawValue>, String> {
    if !value.is_finite() {
        return Err(format!("{value} is not a finite number"));
    }
    let text = if value == 0.0 && value.is_sign_negative() {
        "-0".to_owned()
    } else {
        format_general(value, 17)
    };
    RawValue::from_string(text).map_err(|err| err.to_string())
}

fn exact_numbers(values: &[f64]) -> Result<Vec<Box<RawValue>>, String> {
    values.iter().map(|&value| exact_number(value)).collect()
}

/// A per-level table, which must have values.
fn exact_table(name: &str, values: &[f64]) -> Result<Vec<Box<RawValue>>, String> {
    if values.is_empty() {
        return Err(format!("Data/Misc.lua has an empty {name}"));
    }
    exact_numbers(values)
}

fn exact_levels(values: &BTreeMap<u32, f64>) -> Result<BTreeMap<u32, Box<RawValue>>, String> {
    values
        .iter()
        .map(|(&level, &value)| Ok((level, exact_number(value)?)))
        .collect()
}

/// The monster multipliers by map level under their upstream names.
fn map_level_multipliers(
    levels: &MapLevels,
) -> Result<BTreeMap<&'static str, BTreeMap<u32, Box<RawValue>>>, String> {
    Ok(BTreeMap::from([
        ("mapLevelLifeMult", exact_levels(&levels.life)?),
        ("mapLevelBossLifeMult", exact_levels(&levels.boss_life)?),
        (
            "mapLevelBossAilmentMult",
            exact_levels(&levels.boss_ailment)?,
        ),
    ]))
}

/// A constant of a template file. `true` and `false` are 1 and 0, as the engines read them.
fn template_number(name: &str, value: &Value) -> Result<Box<RawValue>, String> {
    let number = match value {
        Value::Bool(flag) => f64::from(u8::from(*flag)),
        _ => value
            .as_f64()
            .ok_or_else(|| format!("constant {name} is not a number: {value}"))?,
    };
    exact_number(number)
}

fn template_numbers(
    constants: &BTreeMap<String, Value>,
) -> Result<BTreeMap<&str, Box<RawValue>>, String> {
    constants
        .iter()
        .map(|(name, value)| Ok((name.as_str(), template_number(name, value)?)))
        .collect()
}

/// The text of the constants file of `game`.
fn encode(
    game: Game,
    upstream_commit: &str,
    misc: &Misc,
    characters: &[CharacterClass],
    skill_stat_map: &RawValue,
    source: &ConstantsSource,
) -> Result<String, String> {
    let misc_json = match serde_json::to_value(misc) {
        Ok(Value::Object(object)) => object,
        Ok(_) => return Err("Data/Misc.lua is not a table".to_owned()),
        Err(err) => return Err(format!("failed to encode Data/Misc.lua: {err}")),
    };
    let inevitable_crit_damage_bonus_per_reroll = match game {
        Game::Poe1 => None,
        Game::Poe2 => Some(exact_number(
            misc.inevitable_crit_damage_bonus_per_reroll
                .ok_or("Data/Misc.lua has no inevitableCritDamageBonusPerReroll")?,
        )?),
    };
    let map_level_multipliers = match game {
        Game::Poe1 => {
            Some(map_level_multipliers(misc.map_levels.as_ref().ok_or(
                "Data/Misc.lua has no monster multipliers by map level",
            )?)?)
        }
        Game::Poe2 => None,
    };
    let file = ConstantsFile {
        character_constants: template_numbers(&misc.character_constants)?,
        characters,
        game,
        game_constants: misc
            .game_constants
            .iter()
            .map(|(name, &value)| Ok((name.as_str(), exact_number(value)?)))
            .collect::<Result<_, String>>()?,
        gold_respec_prices: exact_table("goldRespecPrices", &misc.gold_respec_prices)?,
        inevitable_crit_damage_bonus_per_reroll,
        map_level_multipliers,
        monster_constants: template_numbers(&misc.monster_constants)?,
        monster_tables: misc
            .tables
            .iter()
            .map(|(&name, values)| Ok((name, exact_table(name, values)?)))
            .collect::<Result<_, String>>()?,
        skill_stat_map,
        upstream_commit,
        misc_constants: misc_constants(&source.misc, &misc_json)?,
        high_precision_mods: high_precision_mods(&source.high_precision_mods),
    };
    let mut text = serde_json::to_string(&file)
        .map_err(|err| format!("failed to encode the {game} constants: {err}"))?;
    text.push('\n');
    Ok(text)
}

/// Writes the constants file of `game` to `out`, after a check that the app can read it. The
/// game constants come from the install at the pinned client build.
pub(super) fn export(
    game: Game,
    pin: &Pin,
    [install, data_src, out]: [&Path; 3],
) -> Result<Value, String> {
    let client_build = pin
        .extracted_build(ExtractedTable::Misc)
        .ok_or_else(|| format!("docs/upstream-pins.toml does not extract the {game} misc table"))?;
    let install = GameInstall::vendored(install.to_path_buf(), client_build).open(game)?;
    let misc = extract_misc(&install)?;
    let characters = extract_characters(&install)?;
    let stat_map = StatMap::read(data_src, game)?;
    let source = read_source(data_src, game)?;
    let text = encode(
        game,
        &pin.commit,
        &misc,
        &characters,
        stat_map.json(),
        &source,
    )?;
    let invalid = |err| format!("invalid {game} constants: {err}");
    match game {
        Game::Poe1 => drop(serde_json::from_str::<Poe1Constants>(&text).map_err(invalid)?),
        Game::Poe2 => drop(serde_json::from_str::<Poe2Constants>(&text).map_err(invalid)?),
    }
    replace_file_atomic(out, &text)?;
    let precision_count: usize = source.high_precision_mods.values().map(BTreeMap::len).sum();
    Ok(json!({
        "game": game,
        "character_constant_count": misc.character_constants.len(),
        "character_class_count": characters.len(),
        "game_constant_count": misc.game_constants.len(),
        "monster_constant_count": misc.monster_constants.len(),
        "monster_table_count": misc.tables.len(),
        "skill_stat_count": stat_map.stat_count(),
        "misc_constant_count": source.misc.len(),
        "high_precision_mod_count": precision_count,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_have_the_text_of_percent_17g() -> Result<(), String> {
        for (value, text) in [
            (5.0, "5"),
            (-200.0, "-200"),
            (0.5, "0.5"),
            (0.1, "0.10000000000000001"),
            (1.0 / 0.033, "30.303030303030301"),
            (1e20, "1e+20"),
            (1e-5, "1.0000000000000001e-05"),
            (-0.0, "-0"),
        ] {
            assert_eq!(exact_number(value)?.get(), text);
        }
        assert!(exact_number(f64::NAN).is_err());
        assert!(exact_number(f64::INFINITY).is_err());
        Ok(())
    }

    fn misc() -> Misc {
        Misc {
            character_constants: BTreeMap::from([
                ("enable_weapon_sets".to_owned(), Value::Bool(true)),
                (
                    "mana_regeneration_rate_per_minute_%".to_owned(),
                    json!(105.0),
                ),
            ]),
            monster_constants: BTreeMap::from([(
                "stun_base_duration_override_ms".to_owned(),
                json!(100.0),
            )]),
            game_constants: BTreeMap::from([("EnduranceChargeDuration".to_owned(), 0.1)]),
            gold_respec_prices: vec![0.0, 25.0],
            tables: BTreeMap::from([("monsterLifeTable", vec![22.0, 7.309_999_942_779_5])]),
            player_minion_intrinsic_stats: Some(BTreeMap::from([(
                "stun_base_duration_override_ms".to_owned(),
                50.0,
            )])),
            inevitable_crit_damage_bonus_per_reroll: Some(10.0),
            map_levels: Some(MapLevels {
                life: BTreeMap::from([(66, 1.01)]),
                boss_life: BTreeMap::from([(1, 1.5)]),
                boss_ailment: BTreeMap::from([(1, 0.81)]),
            }),
        }
    }

    fn characters() -> Vec<CharacterClass> {
        vec![CharacterClass {
            id: 0,
            name: "Marauder".to_owned(),
            base_strength: 15,
            base_dexterity: 7,
            base_intelligence: 7,
            base_max_life: 16,
            base_max_mana: 30,
            min_damage: 2,
            max_damage: 8,
            unarmed_attack_rate: 1.65,
        }]
    }

    #[test]
    fn the_file_has_the_game_constants_the_stat_map_and_the_hand_written_constants()
    -> Result<(), Box<dyn std::error::Error>> {
        let source: ConstantsSource = toml::from_str(
            r#"
            [misc]
            ManaRegenBase = 'data.characterConstants["mana_regeneration_rate_per_minute_%"] / 60 / 100'
            StunBaseDuration = '(data.monsterConstants["stun_base_duration_override_ms"] + data.playerMinionIntrinsicStats["stun_base_duration_override_ms"]) / 1000'
            ServerTickRate = '1 / 0.033'

            [high_precision_mods]
            CritChance = { BASE = 2 }
            "#,
        )?;
        let stat_map = RawValue::from_string(r#"{"a":{"div":33.333333333333336}}"#.to_owned())?;
        let mut misc = misc();
        let characters = characters();
        assert_eq!(
            encode(Game::Poe2, "abc", &misc, &characters, &stat_map, &source)?,
            concat!(
                r#"{"character_constants":{"enable_weapon_sets":1,"#,
                r#""mana_regeneration_rate_per_minute_%":105},"#,
                r#""characters":[{"id":0,"name":"Marauder","base_strength":15,"#,
                r#""base_dexterity":7,"base_intelligence":7,"base_max_life":16,"#,
                r#""base_max_mana":30,"min_damage":2,"max_damage":8,"unarmed_attack_rate":1.65}],"#,
                r#""game":"poe2","#,
                r#""game_constants":{"EnduranceChargeDuration":0.10000000000000001},"#,
                r#""gold_respec_prices":[0,25],"inevitable_crit_damage_bonus_per_reroll":10,"#,
                r#""monster_constants":{"stun_base_duration_override_ms":100},"#,
                r#""monster_tables":{"monsterLifeTable":[22,7.3099999427795002]},"#,
                r#""skill_stat_map":{"a":{"div":33.333333333333336}},"upstream_commit":"abc","#,
                r#""misc_constants":{"ManaRegenBase":0.0175,"ServerTickRate":30.3030303030303,"#,
                r#""StunBaseDuration":0.15},"#,
                r#""high_precision_mods":[{"name":"CritChance","mod_type":"BASE","precision":2}]}"#,
                "\n"
            )
        );
        // PoE 1 has no Inevitable Critical passive, and PoE 2 must have it. Only PoE 1 has the
        // multipliers by map level, and it must have them.
        let poe1 = encode(Game::Poe1, "abc", &misc, &characters, &stat_map, &source)?;
        assert!(!poe1.contains("inevitable_crit_damage_bonus_per_reroll"));
        assert!(poe1.contains(concat!(
            r#""map_level_multipliers":{"mapLevelBossAilmentMult":{"1":0.81000000000000005},"#,
            r#""mapLevelBossLifeMult":{"1":1.5},"mapLevelLifeMult":{"66":1.01}}"#
        )));
        misc.inevitable_crit_damage_bonus_per_reroll = None;
        assert!(encode(Game::Poe2, "abc", &misc, &characters, &stat_map, &source).is_err());
        let mut misc = self::misc();
        misc.map_levels = None;
        assert!(encode(Game::Poe1, "abc", &misc, &characters, &stat_map, &source).is_err());
        let mut misc = self::misc();
        misc.gold_respec_prices.clear();
        assert!(encode(Game::Poe1, "abc", &misc, &characters, &stat_map, &source).is_err());
        Ok(())
    }
}
