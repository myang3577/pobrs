//! `PoE` 1 crafting bench modifiers, with the rules of upstream `Export/Scripts/masters.lua` that
//! write `Data/ModMaster.lua`.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_game_files::{DatRow, DatTable};
use serde::Serialize;

use super::ModText;
use crate::assets::game_files::{OpenInstall, read_table};
use crate::extract::tables::{col_bool, col_key, col_key_list, col_str};

/// A crafting bench modifier in the fields of a `Data/ModMaster.lua` entry.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::extract) struct MasterMod {
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub(in crate::extract) kind: Option<&'static str>,
    pub(in crate::extract) affix: String,
    mod_tags: Vec<String>,
    pub(in crate::extract) lines: Vec<String>,
    pub(in crate::extract) stat_order: Vec<f64>,
    level: i32,
    pub(in crate::extract) group: String,
    /// The item types that the bench crafts it on.
    pub(in crate::extract) types: BTreeMap<&'static str, bool>,
}

#[cfg(test)]
impl MasterMod {
    pub(in crate::extract) fn for_test(
        kind: Option<&'static str>,
        lines: Vec<String>,
        stat_order: Vec<f64>,
        group: String,
        types: BTreeMap<&'static str, bool>,
    ) -> Self {
        Self {
            kind,
            affix: "Crafted".to_owned(),
            mod_tags: Vec::new(),
            lines,
            stat_order,
            level: 1,
            group,
            types,
        }
    }
}

/// The upstream item type of each crafting bench item class.
const ITEM_TYPES: [(&str, &str); 32] = [
    ("LifeFlask", "Flask"),
    ("ManaFlask", "Flask"),
    ("HybridFlask", "Flask"),
    ("Amulet", "Amulet"),
    ("Ring", "Ring"),
    ("Claw", "Claw"),
    ("Dagger", "Dagger"),
    ("Rune Dagger", "Dagger"),
    ("Wand", "Wand"),
    ("One Hand Sword", "One Handed Sword"),
    ("Thrusting One Hand Sword", "Thrusting One Handed Sword"),
    ("One Hand Axe", "One Handed Axe"),
    ("One Hand Mace", "One Handed Mace"),
    ("Bow", "Bow"),
    ("Fishing Rod", "Fishing Rod"),
    ("Staff", "Staff"),
    ("Warstaff", "Staff"),
    ("Two Hand Sword", "Two Handed Sword"),
    ("Two Hand Axe", "Two Handed Axe"),
    ("Two Hand Mace", "Two Handed Mace"),
    ("Quiver", "Quiver"),
    ("Belt", "Belt"),
    ("Gloves", "Gloves"),
    ("Boots", "Boots"),
    ("Body Armour", "Body Armour"),
    ("Helmet", "Helmet"),
    ("Shield", "Shield"),
    ("Sceptre", "Sceptre"),
    ("UtilityFlask", "Flask"),
    ("UtilityFlaskCritical", "Flask"),
    ("Map", "Map"),
    ("Jewel", "Jewel"),
];

/// The enabled bench crafts that add a modifier, in table order.
pub(super) fn extract(install: &OpenInstall, text: &ModText) -> Result<Vec<MasterMod>, String> {
    let categories = read_table(install, "CraftingItemClassCategories")?;
    let classes = read_table(install, "ItemClasses")?;
    let mut mods = Vec::new();
    for craft in read_table(install, "CraftingBenchOptions")?.rows() {
        let Some(mod_index) = col_key(craft, "Mod")? else {
            continue;
        };
        if col_bool(craft, "IsDisabled")? {
            continue;
        }
        let described = text.describe(Game::Poe1, mod_index)?;
        let types = item_types(craft, &categories, &classes)?;
        mods.push(MasterMod {
            kind: match described.generation {
                1 => Some("Prefix"),
                2 => Some("Suffix"),
                _ => None,
            },
            affix: described.name,
            mod_tags: described.mod_tags,
            // Upstream writes one empty line for a modifier without a description.
            lines: if described.lines.is_empty() {
                vec![String::new()]
            } else {
                described.lines
            },
            stat_order: described.stat_order,
            level: described.level,
            group: described.group,
            types,
        });
    }
    Ok(mods)
}

/// The item types of the item classes of a craft. Upstream leaves out a class without one.
fn item_types(
    craft: DatRow<'_>,
    categories: &DatTable,
    classes: &DatTable,
) -> Result<BTreeMap<&'static str, bool>, String> {
    let mut types = BTreeMap::new();
    for category in col_key_list(craft, "ItemCategories")? {
        let category = categories
            .row(category)
            .ok_or("ItemCategories references a missing row")?;
        for class in col_key_list(category, "ItemClasses")? {
            let class = classes
                .row(class)
                .ok_or("ItemClasses references a missing row")?;
            let id = col_str(class, "Id")?;
            if let Some(&(_, item_type)) = ITEM_TYPES.iter().find(|(class, _)| *class == id) {
                types.insert(item_type, true);
            }
        }
    }
    Ok(types)
}
