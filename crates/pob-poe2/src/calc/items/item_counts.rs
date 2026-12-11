//! Counts of the equipped items by rarity, corruption, and type (`CalcSetup.lua:1742-1762`).

use pob_data_gen::game_data::{BaseItemDef, RuneDef};

use crate::calc::setup::Env;
use crate::item::{Item, ItemState, Rarity};

/// Adds an equipped item to the counts. Flasks, charms, and jewels do not count.
pub(super) fn count_item(env: &mut Env, item: &Item, base: Option<&BaseItemDef>, slot: &str) {
    let item_type = base.map_or("", |base| base.item_type.as_str());
    if item_type.ends_with("Flask") || matches!(item_type, "Charm" | "Jewel") {
        return;
    }
    let rarity = match item.rarity {
        Rarity::Unique | Rarity::Relic => "UniqueItem",
        Rarity::Rare => "RareItem",
        Rarity::Magic => "MagicItem",
        Rarity::Normal => "NormalItem",
    };
    let corruption = if item.states.contains(&ItemState::Corrupted) {
        "CorruptedItem"
    } else {
        "NonCorruptedItem"
    };
    let compact = item_type.replace(' ', "");
    let kind = compact.rsplit("Handed").next().unwrap_or_default();
    for name in [rarity, corruption, &format!("{kind}Item")] {
        *env.db
            .state
            .multipliers
            .entry(name.to_owned())
            .or_insert(0.0) += 1.0;
    }
    env.db
        .state
        .set_condition(&format!("{rarity}In{slot}"), true);
}

/// Adds the socketed augments of an item to the counts, and its quality
/// (`CalcSetup.lua:1545-1571`).
pub(super) fn count_augments(env: &mut Env, item: &Item, slot: &str, runes: &[RuneDef]) {
    for name in item.runes.iter().filter(|name| *name != "None") {
        let rune = runes.iter().find(|rune| rune.name == *name);
        let Some(kind) = rune.and_then(|rune| rune.slots.first()).map(|s| &s.kind) else {
            continue;
        };
        let count = if kind == "Idol" {
            "IdolsInEquipment"
        } else {
            "NonIdolAugmentsInEquipment"
        };
        *env.db
            .state
            .multipliers
            .entry(count.to_owned())
            .or_insert(0.0) += 1.0;
    }
    if let Some(quality) = item.quality {
        env.db
            .state
            .set_multiplier(&format!("QualityOn{slot}"), quality);
    }
}

#[cfg(test)]
mod tests {
    use super::count_item;
    use crate::calc::setup::Env;
    use crate::item::{Item, ItemState, Rarity};

    #[test]
    fn items_count_by_rarity_and_corruption() -> Result<(), serde_json::Error> {
        let mut env = Env::new(&pob_fixtures::poe2_constants()?);
        let mut item = Item {
            rarity: Rarity::Rare,
            ..Item::default()
        };
        count_item(&mut env, &item, None, "Ring 1");
        item.states.insert(ItemState::Corrupted);
        count_item(&mut env, &item, None, "Ring 2");
        let counts = &env.db.state.multipliers;
        assert_eq!(counts.get("RareItem"), Some(&2.0));
        assert_eq!(counts.get("CorruptedItem"), Some(&1.0));
        assert_eq!(counts.get("NonCorruptedItem"), Some(&1.0));
        assert_eq!(env.db.state.conditions.get("RareItemInRing 2"), Some(&true));
        Ok(())
    }
}
