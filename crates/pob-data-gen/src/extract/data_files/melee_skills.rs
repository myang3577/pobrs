//! `PoE` 2 default attack skills by weapon class, with the rules of upstream
//! `Export/Scripts/miscdata.lua` that write `Data/CharacterMeleeSkills.lua`.

use std::collections::BTreeMap;

use pob_game_files::{DatRow, DatTable, Value};

use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::tables::{col_key, col_str};

/// The skill gem base item IDs of each main-hand and off-hand item class.
pub(super) type MeleeSkills = BTreeMap<String, BTreeMap<String, Vec<String>>>;

pub(super) fn extract(install: &OpenInstall) -> Result<MeleeSkills, String> {
    let wieldable = read_table(install, "WieldableClasses")?;
    let classes = read_table(install, "ItemClasses")?;
    let gems = read_table(install, "SkillGems")?;
    let bases = read_table(install, "BaseItemTypes")?;
    let class_id = |row: DatRow<'_>, column: &str| -> Result<String, String> {
        let class = linked(row, column, &wieldable)
            .and_then(|wield| linked(wield, "ItemClass", &classes))?;
        col_str(class, "Id")
    };
    let mut skills = MeleeSkills::new();
    for row in read_table(install, "CharacterMeleeSkills")?.rows() {
        let main_hand = class_id(row, "MainHandItem")?;
        let off_hand = class_id(row, "OffHandItem")?;
        let gem_ids = leading_keys(row, "SkillGem")?
            .into_iter()
            .map(|key| {
                let gem = gems.row(key).ok_or("SkillGem references a missing row")?;
                col_str(linked(gem, "BaseItemType", &bases)?, "Id")
            })
            .collect::<Result<_, String>>()?;
        // A later row for the same pair of classes replaces an earlier one.
        skills
            .entry(main_hand)
            .or_default()
            .insert(off_hand, gem_ids);
    }
    Ok(skills)
}

fn linked<'a>(row: DatRow<'_>, column: &str, table: &'a DatTable) -> Result<DatRow<'a>, String> {
    col_key(row, column)?
        .and_then(|key| table.row(key))
        .ok_or_else(|| format!("{column} of row {} references no row", row.index()))
}

/// The keys of a key list up to the first null key, where upstream's `ipairs` stops.
fn leading_keys(row: DatRow<'_>, column: &str) -> Result<Vec<usize>, String> {
    match row.get(column).map_err(|err| err.to_string())? {
        Value::List(items) => Ok(items.iter().map_while(Value::as_key).collect()),
        other => Err(format!("column {column} holds {other:?}, not a list")),
    }
}
