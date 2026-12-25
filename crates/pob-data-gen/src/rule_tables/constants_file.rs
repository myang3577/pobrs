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
use crate::constants::{CharacterClass, Poe1BossStats, Poe1Constants, Poe2Constants};
use crate::extract::pins::{ExtractedTable, Pin};
use crate::extract::{
    MapLevels, Misc, StatMap, extract_boss_stats, extract_characters, extract_misc,
    extract_shapeshift_forms, format_general,
};

/// The constants file. Each game-file number has the text of `%.17g`, which keeps every bit of
/// the `f64`.
#[derive(Serialize)]
struct ConstantsFile<'a> {
    /// Only `PoE` 1 has Pinnacle and Uber boss defense means from `MonsterTypes`.
    #[serde(skip_serializing_if = "Option::is_none")]
    boss_stats: Option<BossStatsJson>,
    character_constants: BTreeMap<&'a str, Box<RawValue>>,
    characters: &'a [CharacterClass],
    game: Game,
    game_constants: BTreeMap<&'a str, Box<RawValue>>,
    gold_respec_prices: Vec<Box<RawValue>>,
    /// Only `PoE` 2 has Hollow Palm Technique.
    #[serde(skip_serializing_if = "Option::is_none")]
    hollow_palm_added_phys: Option<Vec<Vec<Box<RawValue>>>>,
    /// Only `PoE` 2 has the Inevitable Critical passive.
    #[serde(skip_serializing_if = "Option::is_none")]
    inevitable_crit_damage_bonus_per_reroll: Option<Box<RawValue>>,
    /// Only the `PoE` 1 engine reads the monster multipliers by map level.
    #[serde(skip_serializing_if = "Option::is_none")]
    map_level_multipliers: Option<BTreeMap<&'static str, BTreeMap<u32, Box<RawValue>>>>,
    monster_constants: BTreeMap<&'a str, Box<RawValue>>,
    monster_tables: BTreeMap<&'a str, Vec<Box<RawValue>>>,
    /// Only `PoE` 2 has `PlayerMinionIntrinsicStats`.
    #[serde(skip_serializing_if = "Option::is_none")]
    player_minion_intrinsic_stats: Option<BTreeMap<&'a str, Box<RawValue>>>,
    /// Only `PoE` 2 has `ShapeShiftForms`.
    #[serde(skip_serializing_if = "Option::is_none")]
    shapeshift_forms: Option<BTreeMap<&'a str, BTreeMap<&'a str, Box<RawValue>>>>,
    skill_stat_map: &'a RawValue,
    /// Only `PoE` 2 reads `totem_life_mult` from `constants-poe2.json`.
    #[serde(skip_serializing_if = "Option::is_none")]
    totem_life_mult: Option<BTreeMap<u32, Box<RawValue>>>,
    upstream_commit: &'a str,
    misc_constants: Map<String, Value>,
    high_precision_mods: Vec<HighPrecisionMod<'a>>,
}

#[derive(Serialize)]
struct BossStatsJson {
    #[serde(rename = "pinnacle_armor_mean")]
    pinnacle_armor: Box<RawValue>,
    #[serde(rename = "pinnacle_evasion_mean")]
    pinnacle_evasion: Box<RawValue>,
    #[serde(rename = "uber_armor_mean")]
    uber_armor: Box<RawValue>,
    #[serde(rename = "uber_evasion_mean")]
    uber_evasion: Box<RawValue>,
}

fn exact_boss_stats(stats: Poe1BossStats) -> Result<BossStatsJson, String> {
    Ok(BossStatsJson {
        pinnacle_armor: exact_number(stats.pinnacle_armor_mean)?,
        pinnacle_evasion: exact_number(stats.pinnacle_evasion_mean)?,
        uber_armor: exact_number(stats.uber_armor_mean)?,
        uber_evasion: exact_number(stats.uber_evasion_mean)?,
    })
}

fn exact_f64_map(values: &BTreeMap<String, f64>) -> Result<BTreeMap<&str, Box<RawValue>>, String> {
    values
        .iter()
        .map(|(name, &value)| Ok((name.as_str(), exact_number(value)?)))
        .collect()
}

fn exact_shapeshift_forms(
    forms: &BTreeMap<String, BTreeMap<String, f64>>,
) -> Result<BTreeMap<&str, BTreeMap<&str, Box<RawValue>>>, String> {
    forms
        .iter()
        .map(|(form, stats)| Ok((form.as_str(), exact_f64_map(stats)?)))
        .collect()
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

/// Game-specific tables outside `Data/Misc.lua` that go into `constants-<game>.json`.
#[derive(Clone, Copy)]
struct ExtraTables<'a> {
    boss_stats: Option<Poe1BossStats>,
    shapeshift_forms: Option<&'a BTreeMap<String, BTreeMap<String, f64>>>,
}

/// The text of the constants file of `game`.
fn encode(
    game: Game,
    upstream_commit: &str,
    misc: &Misc,
    characters: &[CharacterClass],
    extras: ExtraTables<'_>,
    skill_stat_map: &RawValue,
    source: &ConstantsSource,
) -> Result<String, String> {
    let misc_json = match serde_json::to_value(misc) {
        Ok(Value::Object(object)) => object,
        Ok(_) => return Err("Data/Misc.lua is not a table".to_owned()),
        Err(err) => return Err(format!("failed to encode Data/Misc.lua: {err}")),
    };
    let boss_stats = match game {
        Game::Poe1 => Some(exact_boss_stats(
            extras
                .boss_stats
                .ok_or("PoE 1 constants require boss_stats")?,
        )?),
        Game::Poe2 => None,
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
    let player_minion_intrinsic_stats = match game {
        Game::Poe1 => None,
        Game::Poe2 => Some(exact_f64_map(
            misc.player_minion_intrinsic_stats
                .as_ref()
                .ok_or("Data/Misc.lua has no playerMinionIntrinsicStats")?,
        )?),
    };
    let totem_life_mult = match game {
        Game::Poe1 => None,
        Game::Poe2 => Some(exact_levels(
            misc.totem_life_mult
                .as_ref()
                .ok_or("Data/Misc.lua has no totemLifeMult")?,
        )?),
    };
    let shapeshift_forms = match game {
        Game::Poe1 => None,
        Game::Poe2 => Some(exact_shapeshift_forms(
            extras
                .shapeshift_forms
                .ok_or("PoE 2 constants require shapeshift_forms")?,
        )?),
    };
    let file = ConstantsFile {
        boss_stats,
        character_constants: template_numbers(&misc.character_constants)?,
        characters,
        game,
        game_constants: exact_f64_map(&misc.game_constants)?,
        gold_respec_prices: exact_table("goldRespecPrices", &misc.gold_respec_prices)?,
        hollow_palm_added_phys: match game {
            Game::Poe1 => None,
            Game::Poe2 => Some(
                misc.hollow_palm_added_phys
                    .as_ref()
                    .ok_or("PoE 2 constants require hollow_palm_added_phys")?
                    .iter()
                    .map(|damage| exact_numbers(damage))
                    .collect::<Result<_, _>>()?,
            ),
        },
        inevitable_crit_damage_bonus_per_reroll,
        map_level_multipliers,
        monster_constants: template_numbers(&misc.monster_constants)?,
        monster_tables: misc
            .tables
            .iter()
            .map(|(&name, values)| Ok((name, exact_table(name, values)?)))
            .collect::<Result<_, String>>()?,
        player_minion_intrinsic_stats,
        shapeshift_forms,
        skill_stat_map,
        totem_life_mult,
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
    let boss_stats = match game {
        Game::Poe1 => Some(extract_boss_stats(&install, data_src)?),
        Game::Poe2 => None,
    };
    let shapeshift_forms = match game {
        Game::Poe1 => None,
        Game::Poe2 => Some(extract_shapeshift_forms(&install)?),
    };
    let stat_map = StatMap::read(data_src, game)?;
    let source = read_source(data_src, game)?;
    let text = encode(
        game,
        &pin.commit,
        &misc,
        &characters,
        ExtraTables {
            boss_stats,
            shapeshift_forms: shapeshift_forms.as_ref(),
        },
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
            totem_life_mult: Some(BTreeMap::from([(15, 1.2)])),
            inevitable_crit_damage_bonus_per_reroll: Some(10.0),
            hollow_palm_added_phys: Some(vec![[11.0, 17.0]]),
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

    fn test_source() -> Result<ConstantsSource, toml::de::Error> {
        toml::from_str(
            r#"
            [misc]
            ManaRegenBase = 'data.characterConstants["mana_regeneration_rate_per_minute_%"] / 60 / 100'
            StunBaseDuration = '(data.monsterConstants["stun_base_duration_override_ms"] + data.playerMinionIntrinsicStats["stun_base_duration_override_ms"]) / 1000'
            ServerTickRate = '1 / 0.033'

            [high_precision_mods]
            CritChance = { BASE = 2 }
            "#,
        )
    }

    fn test_boss_stats() -> Poe1BossStats {
        Poe1BossStats {
            pinnacle_armor_mean: 150.0,
            pinnacle_evasion_mean: 125.0,
            uber_armor_mean: 125.0,
            uber_evasion_mean: 116.5,
        }
    }

    fn test_shapeshift_forms() -> BTreeMap<String, BTreeMap<String, f64>> {
        BTreeMap::from([(
            "Wolf".to_owned(),
            BTreeMap::from([(
                "wolf_movement_velocity_+%_when_not_sprinting".to_owned(),
                30.0,
            )]),
        )])
    }

    fn encode_fixture(game: Game, misc: &Misc) -> Result<String, Box<dyn std::error::Error>> {
        let source = test_source()?;
        let stat_map = RawValue::from_string(r#"{"a":{"div":33.333333333333336}}"#.to_owned())?;
        let characters = characters();
        let shapeshift_forms = test_shapeshift_forms();
        let extras = match game {
            Game::Poe1 => ExtraTables {
                boss_stats: Some(test_boss_stats()),
                shapeshift_forms: None,
            },
            Game::Poe2 => ExtraTables {
                boss_stats: None,
                shapeshift_forms: Some(&shapeshift_forms),
            },
        };
        Ok(encode(
            game,
            "abc",
            misc,
            &characters,
            extras,
            &stat_map,
            &source,
        )?)
    }

    #[test]
    fn the_file_has_the_game_constants_the_stat_map_and_the_hand_written_constants()
    -> Result<(), Box<dyn std::error::Error>> {
        let misc = misc();
        assert_eq!(
            encode_fixture(Game::Poe2, &misc)?,
            concat!(
                r#"{"character_constants":{"enable_weapon_sets":1,"#,
                r#""mana_regeneration_rate_per_minute_%":105},"#,
                r#""characters":[{"id":0,"name":"Marauder","base_strength":15,"#,
                r#""base_dexterity":7,"base_intelligence":7,"base_max_life":16,"#,
                r#""base_max_mana":30,"min_damage":2,"max_damage":8,"unarmed_attack_rate":1.65}],"#,
                r#""game":"poe2","#,
                r#""game_constants":{"EnduranceChargeDuration":0.10000000000000001},"#,
                r#""gold_respec_prices":[0,25],"hollow_palm_added_phys":[[11,17]],"#,
                r#""inevitable_crit_damage_bonus_per_reroll":10,"#,
                r#""monster_constants":{"stun_base_duration_override_ms":100},"#,
                r#""monster_tables":{"monsterLifeTable":[22,7.3099999427795002]},"#,
                r#""player_minion_intrinsic_stats":{"stun_base_duration_override_ms":50},"#,
                r#""shapeshift_forms":{"Wolf":{"wolf_movement_velocity_+%_when_not_sprinting":30}},"#,
                r#""skill_stat_map":{"a":{"div":33.333333333333336}},"#,
                r#""totem_life_mult":{"15":1.2},"upstream_commit":"abc","#,
                r#""misc_constants":{"ManaRegenBase":0.0175,"ServerTickRate":30.3030303030303,"#,
                r#""StunBaseDuration":0.15},"#,
                r#""high_precision_mods":[{"name":"CritChance","mod_type":"BASE","precision":2}]}"#,
                "\n"
            )
        );
        // PoE 1 has no Inevitable Critical passive, and PoE 2 must have it. Only PoE 1 has the
        // multipliers by map level and boss stats, and it must have them.
        let poe1 = encode_fixture(Game::Poe1, &misc)?;
        assert!(!poe1.contains("inevitable_crit_damage_bonus_per_reroll"));
        assert!(!poe1.contains("shapeshift_forms"));
        assert!(poe1.contains(concat!(
            r#""boss_stats":{"pinnacle_armor_mean":150,"pinnacle_evasion_mean":125,"#,
            r#""uber_armor_mean":125,"uber_evasion_mean":116.5}"#
        )));
        assert!(poe1.contains(concat!(
            r#""map_level_multipliers":{"mapLevelBossAilmentMult":{"1":0.81000000000000005},"#,
            r#""mapLevelBossLifeMult":{"1":1.5},"mapLevelLifeMult":{"66":1.01}}"#
        )));
        Ok(())
    }

    #[test]
    fn missing_required_game_specific_tables_fail_encoding() {
        let mut no_crit = misc();
        no_crit.inevitable_crit_damage_bonus_per_reroll = None;
        assert!(encode_fixture(Game::Poe2, &no_crit).is_err());

        let mut no_map_levels = misc();
        no_map_levels.map_levels = None;
        assert!(encode_fixture(Game::Poe1, &no_map_levels).is_err());

        let mut no_respec = misc();
        no_respec.gold_respec_prices.clear();
        assert!(encode_fixture(Game::Poe1, &no_respec).is_err());
    }
}
