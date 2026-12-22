//! `PoE` 2 totem life multipliers extracted from `SkillTotemVariations.datc64` and
//! `MonsterVarieties.datc64` (upstream `Export/Scripts/miscdata.lua`, `data.totemLifeMult`).

use std::collections::BTreeMap;

use pob_game_files::DatTable;

use super::super::lua_number;
use crate::extract::tables::{col_int, col_key};

/// First row per `SkillTotem` gives `MonsterVariety.LifeMultiplier / 100` (or `1.0` when the
/// variation has no monster variety).
pub(super) fn totem_life_mult(
    variations: &DatTable,
    monsters: &DatTable,
) -> Result<BTreeMap<u32, f64>, String> {
    let mut multipliers = BTreeMap::new();
    for row in variations.rows() {
        let raw_id = col_int(row, "SkillTotem")?;
        let totem_id =
            u32::try_from(raw_id).map_err(|_| format!("SkillTotem {raw_id} is negative"))?;
        if multipliers.contains_key(&totem_id) {
            continue;
        }
        let mult = match col_key(row, "MonsterVariety")? {
            Some(key) => {
                let monster = monsters.row(key).ok_or_else(|| {
                    format!("SkillTotemVariations.MonsterVariety references missing row {key}")
                })?;
                lua_number(f64::from(col_int(monster, "LifeMultiplier")?) / 100.0)
            }
            None => 1.0,
        };
        multipliers.insert(totem_id, mult);
    }
    Ok(multipliers)
}

#[cfg(test)]
mod tests {
    use pob_game_files::{ColumnType, Value};

    use super::*;
    use crate::extract::tables::{test_dat_col, test_dat_table};

    #[test]
    fn keeps_first_variation_per_totem_and_defaults_null_monster_to_one() -> Result<(), String> {
        let monsters = test_dat_table(
            vec![test_dat_col("LifeMultiplier", ColumnType::Int, false)],
            &[
                vec![Value::Int(120)],
                vec![Value::Int(65)],
                vec![Value::Int(200)],
            ],
        )?;
        let variations = test_dat_table(
            vec![
                test_dat_col("SkillTotem", ColumnType::Int, false),
                test_dat_col("MonsterVariety", ColumnType::Key, false),
            ],
            &[
                vec![Value::Int(1), Value::Key(None)],
                vec![Value::Int(15), Value::Key(Some(0))],
                vec![Value::Int(19), Value::Key(Some(1))],
                vec![Value::Int(19), Value::Key(Some(2))],
            ],
        )?;
        assert_eq!(
            totem_life_mult(&variations, &monsters)?,
            BTreeMap::from([(1, 1.0), (15, 1.2), (19, 0.65)])
        );
        Ok(())
    }
}
