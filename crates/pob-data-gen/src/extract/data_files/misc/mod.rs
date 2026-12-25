//! Game constants and per-level monster tables, with the rules of upstream
//! `Export/Scripts/miscdata.lua` that write `Data/Misc.lua`.

pub(crate) mod boss_stats;
mod map_levels;
pub(crate) mod shapeshift;
mod totems;

use std::collections::BTreeMap;

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, Value};
use serde::Serialize;
use serde_json::Value as Json;

pub(crate) use self::map_levels::MapLevels;
use self::map_levels::map_levels;
use self::totems::totem_life_mult;
use super::lua_number;
use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::tables::{col_int, col_key, col_key_list, col_str, decode_utf16_le};

/// The keys of upstream `Data/Misc.lua` that the constants and game data exports read.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Misc {
    /// Numbers, and `true` or `false`, by stat id.
    pub(crate) character_constants: BTreeMap<String, Json>,
    /// Numbers, and `true` or `false`, by stat id.
    pub(crate) monster_constants: BTreeMap<String, Json>,
    pub(crate) game_constants: BTreeMap<String, f64>,
    pub(crate) gold_respec_prices: Vec<f64>,
    /// The per-level tables, such as `monsterLifeTable`.
    #[serde(flatten)]
    pub(crate) tables: BTreeMap<&'static str, Vec<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) player_minion_intrinsic_stats: Option<BTreeMap<String, f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) totem_life_mult: Option<BTreeMap<u32, f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) inevitable_crit_damage_bonus_per_reroll: Option<f64>,
    /// The lowest and the highest physical damage that Hollow Palm Technique adds, by skill level
    /// from 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) hollow_palm_added_phys: Option<Vec<[f64; 2]>>,
    /// Only the `PoE` 1 engine reads the monster multipliers by map level.
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub(crate) map_levels: Option<MapLevels>,
}

/// `DefaultMonsterStats` columns and the tables of `Data/Misc.lua` that list them by level.
const POE1_MONSTER_COLUMNS: [(&str, &str); 10] = [
    ("Evasion", "monsterEvasionTable"),
    ("Accuracy", "monsterAccuracyTable"),
    ("MonsterLife", "monsterLifeTable"),
    ("AltLife1", "monsterLifeTable2"),
    ("AltLife2", "monsterLifeTable3"),
    ("MinionLife", "monsterAllyLifeTable"),
    ("Damage", "monsterDamageTable"),
    ("MinionDamage", "monsterAllyDamageTable"),
    ("AilmentThreshold", "monsterAilmentThresholdTable"),
    (
        "MonsterPhysConversionMulti",
        "monsterPhysConversionMultiTable",
    ),
];

const POE2_MONSTER_COLUMNS: [(&str, &str); 10] = [
    ("Evasion", "monsterEvasionTable"),
    ("Accuracy", "monsterAccuracyTable"),
    ("MonsterLife", "monsterLifeTable"),
    ("MinionLife", "monsterAllyLifeTable"),
    ("Damage", "monsterDamageTable"),
    ("MinionDamage", "monsterAllyDamageTable"),
    ("Armour", "monsterArmourTable"),
    ("AilmentThreshold", "monsterAilmentThresholdTable"),
    ("PoiseThreshold", "monsterPoiseThresholdTable"),
    ("LeechResistance", "monsterLeechResistanceTable"),
];

const INEVITABLE_CRIT_STAT: &str =
    "oracle_hits_eventually_crit_with_critical_strike_multiplier_+%_final_per_failed_roll";

pub(crate) fn extract(install: &OpenInstall) -> Result<Misc, String> {
    let game = install.game;
    let table = |name| read_table(install, name);
    let monster_stats = table("DefaultMonsterStats")?;
    let constants = table("GameConstants")?;
    let columns = match game {
        Game::Poe1 => &POE1_MONSTER_COLUMNS,
        Game::Poe2 => &POE2_MONSTER_COLUMNS,
    };
    let mut tables = BTreeMap::new();
    for &(column, name) in columns {
        let values = monster_stats
            .rows()
            .map(|row| number(row, column))
            .collect::<Result<_, _>>()?;
        tables.insert(name, values);
    }
    let mut misc = Misc {
        character_constants: template_stats(
            &install.files,
            "Metadata/Characters/Character.ot",
            true,
        )?,
        monster_constants: template_stats(&install.files, "Metadata/Monsters/Monster.ot", false)?,
        game_constants: game_constants(&constants)?,
        gold_respec_prices: Vec::new(),
        tables,
        player_minion_intrinsic_stats: None,
        totem_life_mult: None,
        inevitable_crit_damage_bonus_per_reroll: None,
        hollow_palm_added_phys: None,
        map_levels: None,
    };
    match game {
        Game::Poe1 => {
            // Upstream computes the armour table because the one of `DefaultMonsterStats` is wrong.
            misc.tables
                .insert("monsterArmourTable", poe1_armour(&constants)?);
            misc.gold_respec_prices =
                column(&table("VillageBalancePerLevelShared")?, "GoldRespec")?;
            misc.map_levels = Some(map_levels(
                &table("MonsterMapDifficulty")?,
                &table("MonsterMapBossDifficulty")?,
            )?);
        }
        Game::Poe2 => {
            misc.tables.insert(
                "minionLevelTable",
                column(&table("MinionGemLevelScaling")?, "MinionLevel")?,
            );
            misc.gold_respec_prices = column(&table("GoldRespecPrices")?, "Cost")?;
            let stats = table("Stats")?;
            misc.player_minion_intrinsic_stats = Some(minion_intrinsic_stats(
                &table("PlayerMinionIntrinsicStats")?,
                &stats,
            )?);
            misc.totem_life_mult = Some(totem_life_mult(
                &table("SkillTotemVariations")?,
                &table("MonsterVarieties")?,
            )?);
            misc.inevitable_crit_damage_bonus_per_reroll =
                inevitable_crit_bonus(&table("PassiveSkills")?, &stats)?;
            misc.hollow_palm_added_phys =
                Some(hollow_palm_damage(&table("FlatPhysicalDamageValues")?)?);
        }
    }
    Ok(misc)
}

/// A number cell as upstream writes it into `Data/Misc.lua`.
fn number(row: DatRow<'_>, column: &str) -> Result<f64, String> {
    match row.get(column).map_err(|err| err.to_string())? {
        Value::Int(value) => Ok(f64::from(value)),
        Value::Float(value) => Ok(lua_number(f64::from(value))),
        other => Err(format!("column {column} holds {other:?}, not a number")),
    }
}

fn column(table: &DatTable, name: &str) -> Result<Vec<f64>, String> {
    table.rows().map(|row| number(row, name)).collect()
}

/// The damage of each level. The levels must follow each other from 1.
fn hollow_palm_damage(table: &DatTable) -> Result<Vec<[f64; 2]>, String> {
    table
        .rows()
        .enumerate()
        .map(|(index, row)| {
            let level = col_int(row, "Level")?;
            if usize::try_from(level) != Ok(index + 1) {
                return Err(format!(
                    "FlatPhysicalDamageValues row {index} has level {level}"
                ));
            }
            Ok([number(row, "MinPhys")?, number(row, "MaxPhys")?])
        })
        .collect()
}

/// `Value / Divisor` of each constant. A later row with the same ID replaces an earlier one, and a
/// division by zero leaves the constant out, as in the Lua table that upstream writes.
fn game_constants(table: &DatTable) -> Result<BTreeMap<String, f64>, String> {
    let mut constants = BTreeMap::new();
    for row in table.rows() {
        let id = col_str(row, "Id")?;
        let value = f64::from(col_int(row, "Value")?) / f64::from(col_int(row, "Divisor")?);
        if value.is_finite() {
            constants.insert(id, lua_number(value));
        } else {
            constants.remove(&id);
        }
    }
    Ok(constants)
}

fn constant(table: &DatTable, id: &str) -> Result<f64, String> {
    let row = table
        .rows()
        .find(|row| col_str(*row, "Id").is_ok_and(|value| value == id))
        .ok_or_else(|| format!("GameConstants has no {id}"))?;
    Ok(f64::from(col_int(row, "Value")?) / f64::from(col_int(row, "Divisor")?))
}

fn poe1_armour(constants: &DatTable) -> Result<Vec<f64>, String> {
    let improvement = constant(constants, "MonsterDamageReductionImprovement")?;
    Ok((1..=100)
        .map(|level| {
            let level = f64::from(level);
            ((2.0f64.mul_add(level, 10.0)) * (1.0 + improvement / 100.0).powf(level)).floor()
        })
        .collect())
}

fn stat_id(stats: &DatTable, key: Option<usize>, column: &str) -> Result<String, String> {
    let row = key
        .and_then(|key| stats.row(key))
        .ok_or_else(|| format!("{column} references no stat"))?;
    col_str(row, "Id")
}

fn minion_intrinsic_stats(
    table: &DatTable,
    stats: &DatTable,
) -> Result<BTreeMap<String, f64>, String> {
    table
        .rows()
        .map(|row| {
            Ok((
                stat_id(stats, col_key(row, "Id")?, "PlayerMinionIntrinsicStats.Id")?,
                f64::from(col_int(row, "Value")?),
            ))
        })
        .collect()
}

/// The value of the Inevitable Critical stat of the passive that has it. Upstream assigns it once
/// per match, so the last match wins.
fn inevitable_crit_bonus(passives: &DatTable, stats: &DatTable) -> Result<Option<f64>, String> {
    let mut bonus = None;
    for row in passives.rows() {
        for (index, key) in col_key_list(row, "Stats")?.into_iter().enumerate() {
            if stat_id(stats, Some(key), "PassiveSkills.Stats")? == INEVITABLE_CRIT_STAT {
                bonus = Some(f64::from(col_int(row, &format!("Stat{}", index + 1))?));
            }
        }
    }
    Ok(bonus)
}

/// The `key = value` lines of the `Stats` block of an object template file and, for the
/// character template, of its `Pathfinding` block.
fn template_stats(
    files: &GameFiles,
    path: &str,
    pathfinding: bool,
) -> Result<BTreeMap<String, Json>, String> {
    let bytes = files
        .read(path)
        .map_err(|err| format!("failed to read {path}: {err}"))?;
    Ok(parse_template_stats(&decode_utf16_le(&bytes)?, pathfinding))
}

fn parse_template_stats(text: &str, pathfinding: bool) -> BTreeMap<String, Json> {
    let mut stats = BTreeMap::new();
    let mut in_block = false;
    for line in text.split(['\r', '\n']).filter(|line| !line.is_empty()) {
        if line.starts_with("Stats") || pathfinding && line.starts_with("Pathfinding") {
            in_block = true;
        } else if in_block && line.starts_with('}') {
            in_block = false;
        } else if in_block && line.contains('=') {
            set_template_stat(&mut stats, line);
        }
    }
    stats
}

fn set_template_stat(stats: &mut BTreeMap<String, Json>, line: &str) {
    let compact: String = line.chars().filter(|ch| !ch.is_whitespace()).collect();
    let Some((key, value)) = compact
        .split_once('=')
        .filter(|(_, value)| !value.is_empty())
    else {
        return;
    };
    // Upstream writes the value as Lua code: a name other than `true` or `false` reads as nil,
    // which leaves the key out.
    match template_value(value) {
        Some(value) => stats.insert(key.to_owned(), value),
        None => stats.remove(key),
    };
}

fn template_value(value: &str) -> Option<Json> {
    match value {
        "true" => Some(Json::Bool(true)),
        "false" => Some(Json::Bool(false)),
        _ => value
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite() && !value.starts_with(['i', 'I', 'n', 'N']))
            .map(Json::from),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_stats_and_pathfinding_blocks() {
        let text = "version 2\r\nBase\r\n{\r\n\tnot_a_stat = 3\r\n}\r\nStats\r\n{\r\n\t\
                    base_speed = 37\r\n\tenable_weapon_sets = true\r\n\tgone = 1\r\n\tgone = \
                    name\r\n}\r\nPathfinding\r\n{\r\n\tstep = 0.5\r\n}\r\n";
        let stats = parse_template_stats(text, true);
        assert_eq!(
            stats,
            BTreeMap::from([
                ("base_speed".to_owned(), Json::from(37.0)),
                ("enable_weapon_sets".to_owned(), Json::Bool(true)),
                ("step".to_owned(), Json::from(0.5)),
            ])
        );
        assert!(!parse_template_stats(text, false).contains_key("step"));
    }
}
