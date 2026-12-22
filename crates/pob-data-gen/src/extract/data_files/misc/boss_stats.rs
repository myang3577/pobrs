//! Pinnacle and Uber boss defense multipliers derived from `MonsterTypes.Armour` and
//! `MonsterTypes.Evasion` for the boss list in `data-src/poe1/bosses.toml` (upstream
//! `Export/Enemies/Bosses.txt` and `Modules/Data.lua`).

use std::fs;
use std::path::Path;

use pob_game_files::DatTable;
use serde::Deserialize;

use crate::assets::game_files::{OpenInstall, read_table};
use crate::constants::Poe1BossStats;
use crate::extract::tables::{col_int, index_by_str};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BossList {
    bosses: Vec<BossEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BossEntry {
    name: String,
    monster_type: String,
    #[serde(default)]
    uber: bool,
}

/// Computes the Pinnacle and Uber armor and evasion means from `data-src/poe1/bosses.toml` and
/// the client `MonsterTypes` table.
pub(crate) fn extract(install: &OpenInstall, data_src: &Path) -> Result<Poe1BossStats, String> {
    let path = data_src.join("poe1/bosses.toml");
    let text = fs::read_to_string(&path)
        .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    let list: BossList =
        toml::from_str(&text).map_err(|err| format!("invalid {}: {err}", path.display()))?;
    let monster_types = read_table(install, "MonsterTypes")?;
    compute_boss_stats(&list.bosses, &monster_types)
}

fn compute_boss_stats(
    bosses: &[BossEntry],
    monster_types: &DatTable,
) -> Result<Poe1BossStats, String> {
    let by_id = index_by_str(monster_types, "Id")?;
    let (mut count, mut uber_count) = (0_u32, 0_u32);
    let (mut armor_total, mut evasion_total) = (0.0, 0.0);
    let (mut uber_armor_total, mut uber_evasion_total) = (0.0, 0.0);
    for boss in bosses {
        let &row_index = by_id.get(&boss.monster_type).ok_or_else(|| {
            format!(
                "boss {} references unknown MonsterTypes.Id '{}'",
                boss.name, boss.monster_type
            )
        })?;
        let row = monster_types
            .row(row_index)
            .ok_or_else(|| format!("MonsterTypes row {row_index} out of bounds"))?;
        let armor = f64::from(col_int(row, "Armour")?);
        let evasion = f64::from(col_int(row, "Evasion")?);
        count += 1;
        armor_total += armor;
        evasion_total += evasion;
        if boss.uber {
            uber_count += 1;
            uber_armor_total += armor;
            uber_evasion_total += evasion;
        }
    }
    if count == 0 || uber_count == 0 {
        return Err("boss list must have at least one pinnacle and one uber boss".to_owned());
    }
    Ok(Poe1BossStats {
        pinnacle_armor_mean: 100.0 + armor_total / f64::from(count),
        pinnacle_evasion_mean: 100.0 + evasion_total / f64::from(count),
        uber_armor_mean: 100.0 + uber_armor_total / f64::from(uber_count),
        uber_evasion_mean: 100.0 + uber_evasion_total / f64::from(uber_count),
    })
}

#[cfg(test)]
mod tests {
    use pob_game_files::{ColumnType, Value};

    use super::*;
    use crate::extract::tables::{test_dat_col, test_dat_table};

    #[test]
    fn computes_pinnacle_and_uber_means_from_monster_types() -> Result<(), String> {
        let table = test_dat_table(
            vec![
                test_dat_col("Id", ColumnType::String, false),
                test_dat_col("Armour", ColumnType::Int, false),
                test_dat_col("Evasion", ColumnType::Int, false),
            ],
            &[
                vec![
                    Value::String("UberBoss".to_owned()),
                    Value::Int(50),
                    Value::Int(30),
                ],
                vec![
                    Value::String("PinnacleBoss".to_owned()),
                    Value::Int(100),
                    Value::Int(10),
                ],
            ],
        )?;
        let bosses = [
            BossEntry {
                name: "First".to_owned(),
                monster_type: "UberBoss".to_owned(),
                uber: true,
            },
            BossEntry {
                name: "Second".to_owned(),
                monster_type: "PinnacleBoss".to_owned(),
                uber: false,
            },
        ];
        let stats = compute_boss_stats(&bosses, &table)?;
        assert_eq!(stats.pinnacle_armor_mean, 175.0);
        assert_eq!(stats.pinnacle_evasion_mean, 120.0);
        assert_eq!(stats.uber_armor_mean, 150.0);
        assert_eq!(stats.uber_evasion_mean, 130.0);
        Ok(())
    }
}
