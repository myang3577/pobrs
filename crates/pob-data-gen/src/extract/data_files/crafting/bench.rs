//! `PoE` 1 crafting bench options that add a modifier (`CraftingBenchOptions`).

use super::client::{Client, Items, id, row};
use crate::crafting::BenchDef;
use crate::extract::tables::{col_bool, col_int_list, col_key, col_key_list};

/// Extracts the bench options of equipment and jewels in client order.
pub(super) fn extract(client: &Client<'_>, items: &Items) -> Result<Vec<BenchDef>, String> {
    let mods = client.table("Mods")?;
    let categories = client.table("CraftingItemClassCategories")?;
    let mut options = Vec::new();
    // `master_mods` extracts the bench modifiers of the bundle from the same rows, and the bundle
    // numbers them in this order.
    let mut number = 0;
    for option in client.table("CraftingBenchOptions")?.rows() {
        let Some(mod_key) = col_key(option, "Mod")? else {
            continue;
        };
        if col_bool(option, "IsDisabled")? {
            continue;
        }
        number += 1;
        if col_bool(option, "IsAreaOption")? {
            continue;
        }
        let mut classes = col_key_list(option, "ItemClasses")?;
        for category in col_key_list(option, "ItemCategories")? {
            let category = row(&categories, category, "CraftingItemClassCategories")?;
            classes.extend(col_key_list(category, "ItemClasses")?);
        }
        let item_classes = items.crafted_class_names(classes)?;
        if item_classes.is_empty() {
            continue;
        }
        options.push(BenchDef {
            mod_id: id(&mods, mod_key, "Mods")?,
            affix_id: format!("master_{number}"),
            item_classes,
            cost: items.cost(
                &col_key_list(option, "Cost_BaseItemTypes")?,
                &col_int_list(option, "CostValue")?,
            )?,
        });
    }
    Ok(options)
}
