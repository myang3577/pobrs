//! `PoE` 1 fossils (`DelveCraftingModifiers`) and resonators.

use pob_game_files::{DatRow, DatTable};

use super::client::{Client, Items, id, ids, row, to_u16, to_u32};
use super::plain_text;
use crate::crafting::{FossilDef, FossilEffect, ResonatorDef};
use crate::extract::tables::{col_bool, col_int, col_int_list, col_key, col_key_list, col_str};

const EFFECTS: [(&str, FossilEffect); 5] = [
    ("NoTaglessMods", FossilEffect::NoTaglessMods),
    ("HasLuckyRolls", FossilEffect::LuckyRolls),
    ("FracturesItem", FossilEffect::Fractures),
    ("CorruptsItem", FossilEffect::Corrupts),
    ("RandomWeights", FossilEffect::RandomWeights),
];

struct Tables {
    mods: DatTable,
    tags: DatTable,
    item_tags: DatTable,
    descriptions: DatTable,
}

/// Extracts the fossils in client order. The rows without an item name are the outcomes of the
/// Tangled Fossil.
pub(super) fn fossils(client: &Client<'_>, items: &Items) -> Result<Vec<FossilDef>, String> {
    let tables = Tables {
        mods: client.table("Mods")?,
        tags: client.table("Tags")?,
        item_tags: client.table("DelveCraftingTags")?,
        descriptions: client.table("DelveCraftingModifierDescriptions")?,
    };
    let mut fossils = Vec::new();
    for fossil in client.table("DelveCraftingModifiers")?.rows() {
        let Some(item) = items.traded(fossil)?.filter(|item| !item.name.is_empty()) else {
            continue;
        };
        let mut effects = Vec::new();
        for (column, effect) in EFFECTS {
            if col_bool(fossil, column)? {
                effects.push(effect);
            }
        }
        let mod_ids = |column| ids(&tables.mods, &col_key_list(fossil, column)?, "Mods");
        fossils.push(FossilDef {
            base_id: item.id,
            name: item.name,
            descriptions: tables.descriptions(fossil)?,
            added_mods: mod_ids("AddedMods")?,
            forced_mods: mod_ids("ForcedAddMods")?,
            tag_weights: tables.tag_weights(fossil)?,
            allowed_tags: tables.item_tags(fossil, "AllowedDelveCraftingTags")?,
            forbidden_tags: tables.item_tags(fossil, "ForbiddenDelveCraftingTags")?,
            corrupted_essence_chance: to_u16(col_int(fossil, "CorruptedEssenceChance")?)?,
            effects,
        });
    }
    Ok(fossils)
}

impl Tables {
    fn descriptions(&self, fossil: DatRow<'_>) -> Result<Vec<String>, String> {
        let mut lines = Vec::new();
        for key in col_key_list(fossil, "DelveCraftingModifierDescriptions")? {
            let description = row(&self.descriptions, key, "DelveCraftingModifierDescriptions")?;
            let text = plain_text(&col_str(description, "Description")?);
            lines.extend(text.lines().map(str::to_owned));
        }
        Ok(lines)
    }

    fn tag_weights(&self, fossil: DatRow<'_>) -> Result<Vec<(String, u32)>, String> {
        let mut weights = Vec::new();
        for (tags, values) in [
            ("Weight_Tags", "Weight_Values"),
            ("NegativeWeight_Tags", "NegativeWeight_Values"),
        ] {
            let tags = ids(&self.tags, &col_key_list(fossil, tags)?, "Tags")?;
            let values = col_int_list(fossil, values)?;
            if tags.len() != values.len() {
                return Err(format!(
                    "fossil row {} has {} tags and {} weights",
                    fossil.index(),
                    tags.len(),
                    values.len()
                ));
            }
            for (tag, value) in tags.into_iter().zip(values) {
                weights.push((tag, to_u32(value)?));
            }
        }
        Ok(weights)
    }

    fn item_tags(&self, fossil: DatRow<'_>, column: &str) -> Result<Vec<String>, String> {
        col_key_list(fossil, column)?
            .into_iter()
            .map(|key| {
                let tag = col_key(row(&self.item_tags, key, "DelveCraftingTags")?, "TagsKey")?
                    .ok_or_else(|| format!("DelveCraftingTags row {key} has no tag"))?;
                id(&self.tags, tag, "Tags")
            })
            .collect()
    }
}

/// Extracts the resonators in client order.
pub(super) fn resonators(client: &Client<'_>, items: &Items) -> Result<Vec<ResonatorDef>, String> {
    let mut resonators = Vec::new();
    for currency in client.table("CurrencyItems")?.rows() {
        let reforges_rare = match col_str(currency, "Action")?.as_str() {
            "delve_currency_upgrade" => false,
            "delve_currency_reroll" => true,
            _ => continue,
        };
        if let Some(item) = items.traded(currency)? {
            resonators.push(ResonatorDef {
                sockets: sockets(&item.id)?,
                base_id: item.id,
                name: item.name,
                reforges_rare,
            });
        }
    }
    Ok(resonators)
}

/// The ID of a resonator ends with its size, from 1 (Primitive) to 4 (Prime).
fn sockets(base_id: &str) -> Result<u8, String> {
    base_id
        .chars()
        .next_back()
        .and_then(|digit| digit.to_digit(10))
        .and_then(|sockets| u8::try_from(sockets).ok())
        .filter(|sockets| (1..=4).contains(sockets))
        .ok_or_else(|| format!("the resonator {base_id} does not end with a socket count"))
}
