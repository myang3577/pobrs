//! Sources of the modifiers that let enemies explode (`env.explodeSources`): the passives first,
//! then the items in slot order (`CalcSetup.lua:815-852, 1464`). An item counts before the
//! calculation skips the inactive weapon set and the unallocated jewel sockets.

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

use super::TREE_SOURCE;
use crate::calc::buffs::flasks;
use crate::calc::gear;
use crate::calc::setup::{equipment_slot_available, tree_allows_third_ring};
use crate::item::{ItemBases, ParsedItem};
use crate::mod_parser::ModParser;

/// Slots of an item set, in order (`baseSlots`, `ItemsTab.lua:58`).
const BASE_SLOTS: [&str; 18] = [
    "Weapon 1",
    "Weapon 2",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Ring 3",
    "Belt",
    "Graft 1",
    "Graft 2",
    "Flask 1",
    "Flask 2",
    "Flask 3",
    "Flask 4",
    "Flask 5",
];

/// Slots of items with abyssal sockets.
const ABYSSAL_PARENTS: [&str; 7] = [
    "Weapon 1",
    "Weapon 2",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Belt",
];

/// Slots of the Wickerman, after the other slots.
const WICKERMAN_SLOTS: [&str; 4] = ["Head", "Body", "Arm", "Leg"];

/// Abyssal socket slots of the item in `parent`.
fn abyssal_sockets(parent: &str) -> impl Iterator<Item = String> + '_ {
    (1..=6).map(move |index| format!("{parent} Abyssal Socket {index}"))
}

/// Slots of an item set in upstream's `orderedSlots` order, without the jewel sockets, which
/// come last (`ItemsTab.lua:173-235`).
pub(super) fn ordered_slots() -> impl Iterator<Item = String> {
    BASE_SLOTS
        .into_iter()
        .flat_map(|slot| {
            let mut slots = vec![slot.to_owned()];
            if slot.starts_with("Weapon ") {
                let swap = format!("{slot} Swap");
                slots.extend(abyssal_sockets(&swap));
                slots.insert(1, swap);
            }
            if ABYSSAL_PARENTS.contains(&slot) {
                slots.extend(abyssal_sockets(slot));
            }
            slots
        })
        .chain(WICKERMAN_SLOTS.map(str::to_owned))
}

/// The explosion sources of the build.
pub(in crate::calc) fn explode_sources(
    db: &ModDB<'_>,
    (doc, spec, tree): (&BuildDocument, &TreeSpec, &PassiveTreeData),
    (data, options, parser): (&GameDataBundle, &ItemBases, &ModParser),
) -> Vec<String> {
    let mut sources = of_passives(db);
    let slots = gear::active_slots(doc);
    let third_ring = tree_allows_third_ring(tree, spec, parser);
    let set_items = ordered_slots()
        .filter(|name| equipment_slot_available(name, &tree.tree_version, third_ring))
        .filter_map(|name| slots.iter().find(|slot| slot.name == name))
        .map(|slot| slot.item_id);
    let jewels = spec.sockets.values().copied();
    let items = set_items
        .chain(jewels)
        .filter_map(|id| gear::find_item(doc, id));
    // Each line that lets enemies explode has the word, and parsing every item is slow.
    for raw in items.filter(|raw| raw.text.to_ascii_lowercase().contains("explode")) {
        let parsed = ParsedItem::from_raw_item(raw, options, parser);
        let source = item_source(raw.id, &parsed, data);
        if can_explode(&parsed, &source, parser) {
            sources.push(source);
        }
    }
    sources
}

/// Source of the modifiers of an item. Flasks and tinctures have their own sources.
fn item_source(raw_id: u32, parsed: &ParsedItem, data: &GameDataBundle) -> String {
    let base = parsed
        .base_name
        .as_deref()
        .and_then(|name| data.base_by_name(name));
    match base {
        Some(base) if base.flask.is_some() || base.tincture.is_some() => {
            flasks::mod_source(parsed, base.tincture.is_some())
        }
        _ => gear::item_source(raw_id, parsed),
    }
}

/// Sources of the passives that let enemies explode, without repeats.
fn of_passives(db: &ModDB<'_>) -> Vec<String> {
    let mut sources = Vec::new();
    let flags = db.tabulate(Some(ModType::Flag), &["CanExplode"], &EvalConfig::default());
    let of_tree = flags
        .into_iter()
        .filter_map(|entry| entry.source_mod.source)
        .filter(|source| source.starts_with(TREE_SOURCE));
    for source in of_tree {
        if !sources.contains(&source) {
            sources.push(source);
        }
    }
    sources
}

/// Whether the item lets enemies explode (`baseModList:Flag(nil, "CanExplode")`).
fn can_explode(parsed: &ParsedItem, source: &str, parser: &ModParser) -> bool {
    gear::item_mods_for(parsed, source, parser)
        .iter()
        .any(|m| m.mod_type == ModType::Flag && m.name == "CanExplode" && m.value.is_truthy())
}

#[cfg(test)]
mod tests {
    use super::ordered_slots;

    #[test]
    fn the_swap_weapon_and_its_sockets_come_before_the_sockets_of_the_weapon() {
        let slots: Vec<_> = ordered_slots().collect();
        let position = |name: &str| slots.iter().position(|slot| slot == name);
        assert_eq!(position("Weapon 1"), Some(0));
        assert_eq!(position("Weapon 1 Swap"), Some(1));
        assert_eq!(position("Weapon 1 Swap Abyssal Socket 1"), Some(2));
        assert_eq!(position("Weapon 1 Abyssal Socket 1"), Some(8));
        assert_eq!(position("Weapon 2"), Some(14));
        assert!(position("Body Armour") < position("Amulet"));
        assert_eq!(slots.last().map(String::as_str), Some("Leg"));
    }
}
