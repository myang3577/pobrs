//! The character classes of the client `Characters` table.

use pob_game_files::{DatRow, DatTable};

use crate::assets::game_files::{OpenInstall, read_table};
use crate::constants::CharacterClass;
use crate::extract::attack_rate_from_speed;
use crate::extract::tables::{col_int, col_str};

/// The character classes of the install, in table order.
pub(crate) fn extract(install: &OpenInstall) -> Result<Vec<CharacterClass>, String> {
    classes(&read_table(install, "Characters")?)
}

fn classes(table: &DatTable) -> Result<Vec<CharacterClass>, String> {
    table
        .rows()
        .map(|row| {
            let id = number(row, "IntegerId")?;
            let weapon_speed = number(row, "WeaponSpeed")?;
            if weapon_speed == 0 {
                return Err(format!("Characters.WeaponSpeed is zero for class {id}"));
            }
            Ok(CharacterClass {
                id,
                name: col_str(row, "Name")?,
                base_strength: number(row, "BaseStrength")?,
                base_dexterity: number(row, "BaseDexterity")?,
                base_intelligence: number(row, "BaseIntelligence")?,
                base_max_life: number(row, "BaseMaxLife")?,
                base_max_mana: number(row, "BaseMaxMana")?,
                min_damage: number(row, "MinDamage")?,
                max_damage: number(row, "MaxDamage")?,
                unarmed_attack_rate: attack_rate_from_speed(f64::from(weapon_speed)),
            })
        })
        .collect()
}

fn number(row: DatRow<'_>, column: &str) -> Result<u32, String> {
    let value = col_int(row, column)?;
    u32::try_from(value).map_err(|_| format!("Characters.{column} is negative: {value}"))
}

#[cfg(test)]
mod tests {
    use pob_game_files::{ColumnType, Value};

    use super::*;
    use crate::extract::tables::{test_dat_col, test_dat_table};

    const NUMBERS: [&str; 9] = [
        "IntegerId",
        "BaseStrength",
        "BaseDexterity",
        "BaseIntelligence",
        "BaseMaxLife",
        "BaseMaxMana",
        "MinDamage",
        "MaxDamage",
        "WeaponSpeed",
    ];

    #[test]
    fn reads_each_class_row() -> Result<(), String> {
        let mut cols = vec![test_dat_col("Name", ColumnType::String, false)];
        cols.extend(
            NUMBERS
                .iter()
                .map(|name| test_dat_col(name, ColumnType::Int, false)),
        );
        let row = |name: &str, numbers: [i32; 9]| {
            let mut row = vec![Value::String(name.to_owned())];
            row.extend(numbers.map(Value::Int));
            row
        };
        let rows = [
            row("Marauder", [0, 15, 7, 7, 16, 30, 2, 8, 833]),
            row("Templar", [5, 11, 7, 11, 16, 30, 2, 6, 606]),
        ];
        let classes = classes(&test_dat_table(cols, &rows)?)?;
        assert_eq!(classes.len(), 2);
        assert_eq!(classes[0].unarmed_attack_rate, 1.2);
        assert_eq!(
            classes[1],
            CharacterClass {
                id: 5,
                name: "Templar".to_owned(),
                base_strength: 11,
                base_dexterity: 7,
                base_intelligence: 11,
                base_max_life: 16,
                base_max_mana: 30,
                min_damage: 2,
                max_damage: 6,
                unarmed_attack_rate: 1.65,
            }
        );
        Ok(())
    }
}
