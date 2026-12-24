//! Currency items that change modifiers, rarity, influence, or catalyst quality, or that corrupt an
//! item (`CurrencyItems`, and `TieredCurrency` of `PoE` 2).

use std::collections::BTreeMap;

use pob_core::Game;

use super::client::{Client, Items, to_u16};
use super::plain_text;
use crate::crafting::CurrencyDef;
use crate::extract::tables::{col_int, col_key, col_str};

const POE1_ACTIONS: [&str; 43] = [
    "add_cleansing_fire_implicit_1",
    "add_cleansing_fire_implicit_2",
    "add_cleansing_fire_implicit_3",
    "add_cleansing_fire_implicit_4",
    "add_great_tangle_implicit_1",
    "add_great_tangle_implicit_2",
    "add_great_tangle_implicit_3",
    "add_great_tangle_implicit_4",
    "add_influence_mod_to_rare",
    "add_jewellery_quality",
    "add_mod_and_corrupt_rare_abyss_jewel",
    "add_mod_to_magic",
    "add_mod_to_rare",
    "add_mod_to_rare_eldritch",
    "add_mod_to_rare_hellscape",
    "add_random_jewellery_quality",
    "conflict_orb",
    "consume_zana_influence_upgrade_mods",
    "convert_to_normal",
    "corrupt_item",
    "fracture_random_mod",
    "mutated_add_mod_to_magic",
    "mutated_add_mod_to_rare",
    "mutated_upgrade_magic_to_rare",
    "reflect_jewelry",
    "remove_random_mod",
    "remove_random_mod_eldritch",
    "replace_rare_mod_veiled",
    "reroll",
    "reroll_implicit_mod",
    "reroll_magic",
    "reroll_mod_values",
    "reroll_rare_eldritch",
    "reroll_rare_hellscape",
    "reroll_rare_veiled",
    "transfer_item_influence",
    "transmute_to_magic",
    "transmute_to_random",
    "transmute_to_rare",
    "upgrade_influence_mod",
    "upgrade_magic_to_rare",
    "upgrade_mod_tier_hellscape",
    "upgrade_to_unique_hellscape",
];

/// `PoE` 1 actions of the league items (ducats) and of the Orb of Binding, which the currency
/// exchange does not trade.
const POE1_UNTRADED_ACTIONS: [&str; 7] = [
    "add_deepwater_hazard_belt_mod",
    "add_eldritch_implicit_amulet",
    "add_pantheon_aspect",
    "reroll_rare_infamous",
    "reroll_single_attribute_modifier",
    "split_to_single_explicit",
    "transmute_to_rare_with_sockets",
];

pub(super) const POE2_ACTIONS: [&str; 44] = [
    "add_alternate_quality",
    "add_mod_to_magic",
    "add_mod_to_rare",
    "conquerors_reforge_armour",
    "conquerors_reforge_armour_high",
    "conquerors_reforge_armour_low",
    "conquerors_reforge_armour_mod_tier",
    "conquerors_reforge_ezomyte",
    "conquerors_reforge_jewel",
    "conquerors_reforge_jewellery",
    "conquerors_reforge_jewellery_high",
    "conquerors_reforge_jewellery_low",
    "conquerors_reforge_jewellery_mod_tier",
    "conquerors_reforge_karui",
    "conquerors_reforge_maraketh",
    "conquerors_reforge_vampire_jewellery",
    "conquerors_reforge_weapon",
    "conquerors_reforge_weapon_high",
    "conquerors_reforge_weapon_low",
    "conquerors_reforge_weapon_mod_tier",
    "convert_elemental_resists_to_chaos",
    "convert_elemental_resists_to_cold",
    "convert_elemental_resists_to_fire",
    "convert_elemental_resists_to_lightning",
    "corrupt_item",
    "fracture_random_mod",
    "incursion_armour_quality",
    "incursion_caster_weapon_quality",
    "incursion_corrupt_equipment",
    "incursion_jewellery_quality",
    "incursion_martial_weapon_quality",
    "incursion_mutate_corruption_enchant_armour",
    "incursion_mutate_corruption_enchant_jewel",
    "incursion_mutate_corruption_enchant_jewellery",
    "incursion_mutate_corruption_enchant_weapon",
    "remove_random_mod",
    "reroll",
    "reroll_mod_values",
    "transmute_to_magic",
    "transmute_to_rare",
    "transmute_to_unique",
    "upgrade_magic_to_rare",
    "use_liquid_emotion",
    "use_liquid_emotion_then_fracture",
];

/// The currencies of a client.
pub(super) struct Currencies {
    /// In client order.
    pub(super) exported: Vec<CurrencyDef>,
    /// Traded items with an action that is in no list, and items with a listed action that are not
    /// traded.
    pub(super) left_out: Vec<LeftOut>,
}

/// A currency item that is not exported as a currency.
pub(super) struct LeftOut {
    pub(super) base_id: String,
    pub(super) name: String,
    pub(super) action: String,
}

/// Extracts the currencies.
pub(super) fn extract(client: &Client<'_>, items: &Items) -> Result<Currencies, String> {
    let (traded, untraded): (&[&str], &[&str]) = match client.game {
        Game::Poe1 => (&POE1_ACTIONS, &POE1_UNTRADED_ACTIONS),
        Game::Poe2 => (&POE2_ACTIONS, &[]),
    };
    let min_mod_levels = min_mod_levels(client)?;
    let mut exported: Vec<CurrencyDef> = Vec::new();
    let mut left_out = Vec::new();
    for row in client.table("CurrencyItems")?.rows() {
        let action = col_str(row, "Action")?;
        if col_key(row, "BaseItemType")?.is_none() {
            continue;
        }
        let item = items.of_row(row)?;
        let listed = traded.contains(&action.as_str());
        let is_traded = items.is_traded(&item);
        if !(listed && is_traded || untraded.contains(&action.as_str())) {
            if listed || is_traded {
                left_out.push(LeftOut {
                    base_id: item.id,
                    name: item.name,
                    action,
                });
            }
            continue;
        }
        exported.push(CurrencyDef {
            min_mod_level: min_mod_levels.get(&item.key).copied().unwrap_or(0),
            base_id: item.id,
            name: item.name,
            action,
            description: plain_text(&col_str(row, "Description")?),
        });
    }
    match traded
        .iter()
        .chain(untraded)
        .find(|action| !exported.iter().any(|def| def.action == **action))
    {
        Some(action) => Err(format!("no currency item has the action {action}")),
        None => Ok(Currencies { exported, left_out }),
    }
}

/// The lowest level of the modifiers of the better currency tiers, by base item key.
fn min_mod_levels(client: &Client<'_>) -> Result<BTreeMap<usize, u16>, String> {
    let mut levels = BTreeMap::new();
    if client.game == Game::Poe2 {
        for row in client.table("TieredCurrency")?.rows() {
            if let Some(key) = col_key(row, "BaseItemType")? {
                levels.insert(key, to_u16(col_int(row, "MinimumModLevel")?)?);
            }
        }
    }
    Ok(levels)
}
