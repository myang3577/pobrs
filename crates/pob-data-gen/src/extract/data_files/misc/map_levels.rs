//! Monster multipliers by map area level, with the rules of upstream
//! `Export/Scripts/miscdata.lua` that write `data.mapLevelLifeMult`, `data.mapLevelBossLifeMult`,
//! and `data.mapLevelBossAilmentMult` into `Data/Misc.lua`.

use std::collections::BTreeMap;

use pob_game_files::{DatRow, DatTable};
use serde::Serialize;

use super::super::lua_number;
use crate::extract::tables::col_int;

/// The multipliers by area level, under their upstream names.
#[derive(Debug, PartialEq, Serialize)]
pub(crate) struct MapLevels {
    #[serde(rename = "mapLevelLifeMult")]
    pub(crate) life: BTreeMap<u32, f64>,
    #[serde(rename = "mapLevelBossLifeMult")]
    pub(crate) boss_life: BTreeMap<u32, f64>,
    #[serde(rename = "mapLevelBossAilmentMult")]
    pub(crate) boss_ailment: BTreeMap<u32, f64>,
}

/// The multipliers of the `MonsterMapDifficulty` and `MonsterMapBossDifficulty` tables. A later
/// row of an area level replaces an earlier one, as in the Lua table that upstream writes.
pub(super) fn map_levels(monsters: &DatTable, bosses: &DatTable) -> Result<MapLevels, String> {
    let percent = |value: i32| lua_number(1.0 + f64::from(value) / 100.0);
    let mut levels = MapLevels {
        life: BTreeMap::new(),
        boss_life: BTreeMap::new(),
        boss_ailment: BTreeMap::new(),
    };
    for row in monsters.rows() {
        let life = percent(col_int(row, "LifePercentIncrease")?);
        levels.life.insert(area_level(row)?, life);
    }
    for row in bosses.rows() {
        let level = area_level(row)?;
        let life = percent(col_int(row, "BossLifePercentIncrease")?);
        let ailment = percent(col_int(row, "BossAilmentPercentDecrease")?);
        levels.boss_life.insert(level, life);
        levels.boss_ailment.insert(level, ailment);
    }
    Ok(levels)
}

fn area_level(row: DatRow<'_>) -> Result<u32, String> {
    let level = col_int(row, "AreaLevel")?;
    u32::try_from(level).map_err(|_| format!("area level {level} is negative"))
}

#[cfg(test)]
mod tests {
    use pob_game_files::{ColumnType, Value};

    use super::*;
    use crate::extract::tables::{test_dat_col, test_dat_table};

    fn table(columns: &[&str], rows: &[[i32; 3]]) -> Result<DatTable, String> {
        let cols: Vec<_> = columns
            .iter()
            .map(|name| test_dat_col(name, ColumnType::Int, false))
            .collect();
        let rows: Vec<Vec<Value>> = rows
            .iter()
            .map(|row| row.map(Value::Int).to_vec())
            .collect();
        test_dat_table(cols, &rows)
    }

    #[test]
    fn multipliers_are_one_plus_the_percent_by_area_level() -> Result<(), String> {
        let monsters = table(
            &["AreaLevel", "LifePercentIncrease", "DamagePercentIncrease"],
            &[[66, 1, 0], [90, 166, 0]],
        )?;
        let bosses = table(
            &[
                "AreaLevel",
                "BossLifePercentIncrease",
                "BossAilmentPercentDecrease",
            ],
            &[[1, 50, -19], [83, 1864, -53]],
        )?;
        let levels = map_levels(&monsters, &bosses)?;
        assert_eq!(levels.life, BTreeMap::from([(66, 1.01), (90, 2.66)]));
        assert_eq!(levels.boss_life, BTreeMap::from([(1, 1.5), (83, 19.64)]));
        assert_eq!(levels.boss_ailment, BTreeMap::from([(1, 0.81), (83, 0.47)]));
        Ok(())
    }
}
