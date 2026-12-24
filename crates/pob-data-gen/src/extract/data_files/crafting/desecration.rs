//! `PoE` 2 omens that change the next use of a currency, and the bones that desecrate an item
//! (`AbyssBenchTicketTypes`).

use super::client::{Client, Items, id, to_u16};
use super::plain_text;
use crate::crafting::{BoneDef, OmenDef};
use crate::extract::tables::{col_int, col_key, col_key_list, col_str};

/// Starts of the IDs of the omens that act on a character or a Waystone.
const OTHER_OMENS: [&str; 3] = ["OmenOnLowLife", "OmenOnDeath", "OmenOnChaosMap"];

/// Extracts the crafting omens in client order.
pub(super) fn omens(client: &Client<'_>, items: &Items) -> Result<Vec<OmenDef>, String> {
    let mut omens = Vec::new();
    for currency in client.table("CurrencyItems")?.rows() {
        if col_str(currency, "Action")? != "toggle_item" {
            continue;
        }
        let item = items.of_row(currency)?;
        let name = item.id.rsplit('/').next().unwrap_or_default();
        if !name.starts_with("OmenOn") || OTHER_OMENS.iter().any(|other| name.starts_with(other)) {
            continue;
        }
        omens.push(OmenDef {
            disabled: !items.is_traded(&item),
            base_id: item.id,
            name: item.name,
            description: plain_text(&col_str(currency, "Description")?),
        });
    }
    Ok(omens)
}

/// Extracts the bones for equipment and jewels in client order.
pub(super) fn bones(client: &Client<'_>, items: &Items) -> Result<Vec<BoneDef>, String> {
    let tags = client.table("Tags")?;
    let mut bones = Vec::new();
    for bone in client.table("AbyssBenchTicketTypes")?.rows() {
        let Some(item) = items.traded(bone)? else {
            continue;
        };
        let item_classes = items.crafted_class_names(col_key_list(bone, "UsableOnItemClasses")?)?;
        if item_classes.is_empty() {
            continue;
        }
        let max_item_level = to_u16(col_int(bone, "MaximumItemLevel")?)?;
        bones.push(BoneDef {
            base_id: item.id,
            name: item.name,
            item_classes,
            max_item_level: (max_item_level > 0).then_some(max_item_level),
            min_mod_level: to_u16(col_int(bone, "MinimumModLevel")?)?,
            tag: col_key(bone, "Tag")?
                .map(|key| id(&tags, key, "Tags"))
                .transpose()?,
        });
    }
    Ok(bones)
}
