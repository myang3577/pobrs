//! `PoE` 2 shapeshift form inherent stats extracted from `ShapeShiftForms.datc64` and
//! `Stats.datc64`.

use std::collections::BTreeMap;

use pob_game_files::DatTable;

use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::tables::{col_int_list, col_key_list, col_str};

/// Maps each `ShapeShiftForms.Name` to its `(stat_id -> value)` map.
pub(crate) fn extract(
    install: &OpenInstall,
) -> Result<BTreeMap<String, BTreeMap<String, f64>>, String> {
    let forms = read_table(install, "ShapeShiftForms")?;
    let stats = read_table(install, "Stats")?;
    shapeshift_forms(&forms, &stats)
}

fn shapeshift_forms(
    forms: &DatTable,
    stats: &DatTable,
) -> Result<BTreeMap<String, BTreeMap<String, f64>>, String> {
    let mut result = BTreeMap::new();
    for row in forms.rows() {
        let name = col_str(row, "Name")?;
        if name.is_empty() {
            continue;
        }
        let stat_keys = col_key_list(row, "Stat")?;
        let stat_values = col_int_list(row, "StatValues")?;
        let mut form_stats = BTreeMap::new();
        for (key, value) in stat_keys.into_iter().zip(stat_values) {
            let stat_row = stats
                .row(key)
                .ok_or_else(|| format!("ShapeShiftForms.Stat references missing row {key}"))?;
            form_stats.insert(col_str(stat_row, "Id")?, f64::from(value));
        }
        result.insert(name, form_stats);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use pob_game_files::{ColumnType, Value};

    use super::*;
    use crate::extract::tables::{test_dat_col, test_dat_table};

    #[test]
    fn maps_form_names_to_their_stat_values() -> Result<(), String> {
        let stats = test_dat_table(
            vec![test_dat_col("Id", ColumnType::String, false)],
            &[
                vec![Value::String(
                    "physical_damage_reduction_rating_per_level".to_owned(),
                )],
                vec![Value::String(
                    "wolf_movement_velocity_+%_when_not_sprinting".to_owned(),
                )],
            ],
        )?;
        let forms = test_dat_table(
            vec![
                test_dat_col("Name", ColumnType::String, false),
                test_dat_col("Stat", ColumnType::Key, true),
                test_dat_col("StatValues", ColumnType::Int, true),
            ],
            &[
                vec![
                    Value::String("WereBear".to_owned()),
                    Value::List(vec![Value::Key(Some(0))]),
                    Value::List(vec![Value::Int(10)]),
                ],
                vec![
                    Value::String("Wolf".to_owned()),
                    Value::List(vec![Value::Key(Some(1))]),
                    Value::List(vec![Value::Int(30)]),
                ],
            ],
        )?;
        let extracted = shapeshift_forms(&forms, &stats)?;
        assert_eq!(
            extracted["WereBear"]["physical_damage_reduction_rating_per_level"],
            10.0
        );
        assert_eq!(
            extracted["Wolf"]["wolf_movement_velocity_+%_when_not_sprinting"],
            30.0
        );
        Ok(())
    }
}
