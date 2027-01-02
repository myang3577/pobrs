//! Counts of the equipped items by rarity, corruption, and type (`CalcSetup.lua:1742-1762`).

use std::collections::{BTreeMap, BTreeSet};

use pob_data_gen::game_data::{BaseItemDef, RuneDef};

use crate::calc::setup::Env;
use crate::item::{Item, ItemState, Rarity};

/// Adds an equipped item to the counts. Flasks, charms, and jewels do not count. `effective` is
/// the item whose modifiers and corruption apply: for Kalandra's Touch the ring that it reflects.
pub(super) fn count_item(
    env: &mut Env,
    (item, effective): (&Item, &Item),
    base: Option<&BaseItemDef>,
    slot: &str,
) {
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
    let corruption = if effective.states.contains(&ItemState::Corrupted) {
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
    // Affinities count each equipped item once per modifier tag (`CalcSetup.lua:1781-1794`).
    let mut item_tags = BTreeSet::new();
    let lines = [
        &effective.enchant_lines,
        &effective.implicit_lines,
        &effective.explicit_lines,
    ];
    for line in lines.into_iter().flatten() {
        if effective.is_line_active(line) {
            for tag in &line.tags {
                item_tags.insert(tag.as_str());
            }
        }
    }
    for tag in item_tags {
        *env.db
            .state
            .multipliers
            .entry(format!("AffinityItem{tag}"))
            .or_insert(0.0) += 1.0;
    }
}

/// Adds the socketed augments of an item to the counts, and its quality
/// (`CalcSetup.lua:1545-1571`).
pub(super) fn count_augments(env: &mut Env, item: &Item, slot: &str, runes: &[RuneDef]) {
    for name in item.runes.iter().filter(|name| *name != "None") {
        *env.gear.augments.entry(name.clone()).or_default() += 1;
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

/// The augments that are over a limit, one line for each limit with the sorted names of its
/// augments (`augmentLimitWarning` in `CalcSetup.lua:1786-1806`).
pub(super) fn augment_limits(augments: &BTreeMap<String, u32>, runes: &[RuneDef]) -> Vec<String> {
    let mut limits: BTreeMap<&str, (u32, u32, Vec<&str>)> = BTreeMap::new();
    for (name, count) in augments {
        let Some(slot) = runes
            .iter()
            .find(|rune| rune.name == *name)
            .and_then(|rune| rune.slots.first())
        else {
            continue;
        };
        let Some(max) = slot.limit else {
            continue;
        };
        let key = slot.limit_id.as_deref().unwrap_or(name);
        let limit = limits.entry(key).or_insert((0, max, Vec::new()));
        limit.0 += count;
        limit.2.push(name);
    }
    limits
        .into_values()
        .filter(|(count, max, _)| count > max)
        .map(|(_, _, mut names)| {
            names.sort_unstable();
            names.join(", ")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pob_data_gen::game_data::{RuneDef, RuneSlotMods};

    use super::{augment_limits, count_item};
    use crate::calc::setup::Env;
    use crate::item::{Item, ItemState, Rarity};

    #[test]
    fn items_count_by_rarity_and_corruption() -> Result<(), serde_json::Error> {
        let parser = crate::mod_parser::ModParser::empty();
        let mut env = Env::new(&pob_fixtures::poe2_constants()?, &parser);
        let mut item = Item {
            rarity: Rarity::Rare,
            ..Item::default()
        };
        count_item(&mut env, (&item, &item), None, "Ring 1");
        item.states.insert(ItemState::Corrupted);
        count_item(&mut env, (&item, &item), None, "Ring 2");
        let counts = &env.db.state.multipliers;
        assert_eq!(counts.get("RareItem"), Some(&2.0));
        assert_eq!(counts.get("CorruptedItem"), Some(&1.0));
        assert_eq!(counts.get("NonCorruptedItem"), Some(&1.0));
        assert_eq!(env.db.state.conditions.get("RareItemInRing 2"), Some(&true));
        Ok(())
    }

    #[test]
    fn affinity_tags_count_each_equipped_item_once_per_tag() -> Result<(), serde_json::Error> {
        let parser = crate::mod_parser::ModParser::empty();
        let mut env = Env::new(&pob_fixtures::poe2_constants()?, &parser);
        let boots = crate::item::parse_item(
            "Rarity: RARE\nBoots\nRough Greaves\nImplicits: 1\n\
             {tags:speed}10% increased Movement Speed\n\
             {tags:speed,life}20% increased Movement Speed",
            &parser,
        );
        let ring = crate::item::parse_item(
            "Rarity: RARE\nBand\nGold Ring\nImplicits: 0\n\
             {tags:speed,energy_shield}+10 to maximum Energy Shield",
            &parser,
        );
        count_item(&mut env, (&boots, &boots), None, "Boots");
        count_item(&mut env, (&ring, &ring), None, "Ring 1");
        let counts = &env.db.state.multipliers;
        assert_eq!(counts.get("AffinityItemspeed"), Some(&2.0));
        assert_eq!(counts.get("AffinityItemlife"), Some(&1.0));
        assert_eq!(counts.get("AffinityItemenergy_shield"), Some(&1.0));
        Ok(())
    }

    fn rune(name: &str, limit: Option<u32>, limit_id: Option<&str>) -> RuneDef {
        RuneDef {
            name: name.to_owned(),
            base_id: String::new(),
            slots: vec![RuneSlotMods {
                slot: "helmet".to_owned(),
                kind: "SoulCore".to_owned(),
                lines: Vec::new(),
                stat_order: Vec::new(),
                bonded: Vec::new(),
                bonded_stat_order: Vec::new(),
                can_socket_in_unique_items: true,
                can_socket_in_jewelry: true,
                can_socket_in_chakra_slots: false,
                req_level: 1,
                limit,
                limit_id: limit_id.map(str::to_owned),
            }],
        }
    }

    #[test]
    fn augments_over_a_shared_limit_warn_once() {
        let runes = [
            rune("Soul Core of Jiquani", Some(1), None),
            rune("Ancient B", Some(1), Some("AncientAugment")),
            rune("Ancient A", Some(1), Some("AncientAugment")),
            rune("Desert Rune", None, None),
        ];
        let counts = |entries: &[(&str, u32)]| -> BTreeMap<String, u32> {
            entries
                .iter()
                .map(|(name, count)| ((*name).to_owned(), *count))
                .collect()
        };
        let used = counts(&[
            ("Soul Core of Jiquani", 2),
            ("Ancient B", 1),
            ("Ancient A", 1),
            ("Desert Rune", 5),
        ]);
        // `CalcSetup.lua:1786-1806`: the names of a shared limit are sorted and joined.
        assert_eq!(
            augment_limits(&used, &runes),
            ["Ancient A, Ancient B", "Soul Core of Jiquani"]
        );
        let within = counts(&[("Soul Core of Jiquani", 1), ("Ancient A", 1)]);
        assert_eq!(augment_limits(&within, &runes), [] as [String; 0]);
    }
}
