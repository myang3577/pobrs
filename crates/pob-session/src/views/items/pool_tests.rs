use std::collections::{BTreeMap, BTreeSet};

use pob_build::{EquippedSlot, ItemChange, ItemComparison, item_craft_state};
use pob_core::Game;
use pob_core::build_xml::RawItem;

use super::BuildItemView;
use super::pool::{
    ANY_LOADOUT, CURRENT_LOADOUT, NOT_EQUIPPED, UNUSED_ITEMS, comparison_heading,
    delete_confirm_message, in_loadout, loadout_options, resolve_ctrl_click_slot, shown_loadout,
    unused_item_ids, usage_text,
};
use crate::views::set_views::{ItemSetSummary, SetViews, TreeSpecSummary};

#[derive(Default)]
struct Spec<'a> {
    id: u32,
    rarity: &'a str,
    name: &'a str,
    base: &'a str,
    slots: &'a [&'a str],
    equipped: Option<&'a str>,
    first_equipped: Option<(&'a str, Option<u32>)>,
    jewel: bool,
    sets: Option<&'a [u32]>,
    specs: &'a [u32],
}

fn pool_item(spec: &Spec<'_>) -> BuildItemView {
    let raw = format!("Rarity: {}\n{}\n{}", spec.rarity, spec.name, spec.base);
    let used_in_sets = spec.sets.map_or_else(
        || spec.equipped.map_or_default(|_| vec![1]),
        <[u32]>::to_vec,
    );
    let first_equipped = spec
        .first_equipped
        .or_else(|| spec.equipped.map(|slot| (slot, None)))
        .map(|(label, item_set)| EquippedSlot {
            label: label.to_owned(),
            item_set,
        });
    let text = RawItem {
        text: raw.clone(),
        ..RawItem::default()
    };
    BuildItemView {
        item_type: None,
        weapon_type: None,
        base_id: None,
        id: spec.id,
        title: format!("{} — {}", spec.name, spec.base),
        name: super::item_name(&raw),
        craft_state: item_craft_state(Game::Poe1, &text),
        raw,
        equipped_slot: spec.equipped.map(str::to_owned),
        used_in_sets,
        used_in_specs: spec.specs.to_vec(),
        first_equipped,
        is_jewel: spec.jewel,
        compatible_slots: spec.slots.iter().map(|slot| (*slot).to_owned()).collect(),
        controls: pob_build::ItemControlsMeta::default(),
    }
}

const RINGS: &[&str] = &["Ring 1", "Ring 2"];
const WEAPONS: &[&str] = &["Weapon 1", "Weapon 2", "Weapon 1 Swap", "Weapon 2 Swap"];

fn items() -> Vec<BuildItemView> {
    vec![
        pool_item(&Spec {
            id: 1,
            rarity: "RARE",
            name: "Doom Loop",
            base: "Iron Ring",
            slots: RINGS,
            ..Spec::default()
        }),
        pool_item(&Spec {
            id: 2,
            rarity: "UNIQUE",
            name: "Andvarius",
            base: "Gold Ring",
            slots: RINGS,
            ..Spec::default()
        }),
        pool_item(&Spec {
            id: 3,
            rarity: "NORMAL",
            name: "Plain Sash",
            base: "Heavy Belt",
            slots: &["Belt"],
            ..Spec::default()
        }),
        pool_item(&Spec {
            id: 4,
            rarity: "MAGIC",
            name: "Azure Amulet",
            base: "Jade Amulet",
            slots: &["Amulet"],
            equipped: Some("Amulet"),
            ..Spec::default()
        }),
        pool_item(&Spec {
            id: 5,
            rarity: "RARE",
            name: "Grim Eye",
            base: "Cobalt Jewel",
            first_equipped: Some(("Socket", None)),
            jewel: true,
            ..Spec::default()
        }),
        pool_item(&Spec {
            id: 6,
            rarity: "MAGIC",
            name: "Storm Cleaver",
            base: "Siege Axe",
            slots: WEAPONS,
            ..Spec::default()
        }),
    ]
}

fn sets() -> SetViews {
    SetViews {
        tree_specs: [(1, "Leveling"), (2, "Bossing")]
            .map(|(id, title)| TreeSpecSummary {
                id,
                title: title.to_owned(),
                older_version: None,
            })
            .to_vec(),
        active_spec: 1,
        tree_versions: None,
        item_sets: [(1, "Default"), (4, "Mapping")]
            .map(|(id, title)| ItemSetSummary {
                id,
                title: title.to_owned(),
                slots: Vec::new(),
            })
            .to_vec(),
        item_set_slots: BTreeMap::new(),
        active_item_set: 1,
        weapon_set: 1,
        weapon_set_count: 2,
        skill_sets: Vec::new(),
        active_skill_set: 1,
        config_sets: Vec::new(),
        active_config_set: 1,
        loadouts: Vec::new(),
    }
}

fn socketed() -> BTreeSet<u32> {
    BTreeSet::from([5])
}

fn names_of(choice: &str) -> Vec<String> {
    let sets = sets();
    items()
        .into_iter()
        .filter(|item| in_loadout(item, &sets, choice, &socketed()))
        .map(|item| item.name)
        .collect()
}

#[test]
fn names_the_use_of_an_item_that_the_active_set_and_tree_do_not_use() {
    let mut list = items();
    list[0].used_in_sets = vec![4];
    list[1].used_in_specs = vec![2];
    let sets = sets();
    let uses: Vec<Option<String>> = list
        .iter()
        .map(|item| usage_text(item, &sets, &socketed()))
        .collect();
    assert_eq!(uses[0].as_deref(), Some("Used in 'Mapping'"));
    assert_eq!(uses[1].as_deref(), Some("Used in 'Bossing'"));
    assert_eq!(uses[2].as_deref(), Some("Unused"));
    assert_eq!(uses[3], None);
    assert_eq!(uses[4], None);
    assert_eq!(list[0].name, "Doom Loop, Iron Ring");
}

#[test]
fn filters_any_current_unused_and_set_loadouts() {
    assert_eq!(names_of(ANY_LOADOUT).len(), 6);
    assert_eq!(names_of(NOT_EQUIPPED), names_of(UNUSED_ITEMS));
    assert_eq!(
        names_of(CURRENT_LOADOUT),
        ["Azure Amulet", "Grim Eye, Cobalt Jewel"]
    );
    assert_eq!(names_of("Default"), ["Azure Amulet"]);
    assert_eq!(names_of("Mapping"), Vec::<String>::new());
    assert_eq!(
        names_of(UNUSED_ITEMS),
        [
            "Doom Loop, Iron Ring",
            "Andvarius, Gold Ring",
            "Plain Sash",
            "Storm Cleaver"
        ]
    );
    let sets = sets();
    assert_eq!(
        loadout_options(&sets),
        [
            NOT_EQUIPPED,
            ANY_LOADOUT,
            CURRENT_LOADOUT,
            UNUSED_ITEMS,
            "Default",
            "Mapping"
        ]
    );
    assert_eq!(shown_loadout(&sets, "Gone"), NOT_EQUIPPED);
    assert_eq!(shown_loadout(&sets, "Mapping"), "Mapping");
}

#[test]
fn lists_the_unused_items_and_counts_inactive_spec_jewels_as_used() {
    assert_eq!(unused_item_ids(&items(), &socketed()), [1, 2, 3, 6]);
    let jewel = pool_item(&Spec {
        id: 7,
        rarity: "RARE",
        name: "Spec Two Eye",
        base: "Crimson Jewel",
        jewel: true,
        specs: &[2],
        ..Spec::default()
    });
    assert_eq!(unused_item_ids(&[jewel], &socketed()), Vec::<u32>::new());
}

#[test]
fn names_the_first_equipped_slot_its_item_set_and_the_tree_socket() {
    let sets = sets();
    let list = items();
    assert_eq!(delete_confirm_message(&list[0], Game::Poe1, &sets), None);
    assert_eq!(
        delete_confirm_message(&list[3], Game::Poe1, &sets).as_deref(),
        Some("Azure Amulet is currently equipped in Amulet.\nAre you sure you want to delete it?")
    );
    let in_other_set = pool_item(&Spec {
        id: 1,
        rarity: "RARE",
        name: "Doom Loop",
        base: "Iron Ring",
        first_equipped: Some(("Ring 1", Some(4))),
        sets: Some(&[4]),
        ..Spec::default()
    });
    let message = delete_confirm_message(&in_other_set, Game::Poe1, &sets).unwrap_or_default();
    assert!(
        message
            .starts_with("Doom Loop, Iron Ring is currently equipped in Ring 1 in set 'Mapping'.")
    );
    let socket_message = delete_confirm_message(&list[4], Game::Poe1, &sets).unwrap_or_default();
    assert!(socket_message.starts_with("Grim Eye, Cobalt Jewel is currently equipped in Socket."));
    let hidden = pool_item(&Spec {
        id: 8,
        rarity: "RARE",
        name: "Hidden",
        base: "Searching Eye Jewel",
        jewel: true,
        sets: Some(&[4]),
        ..Spec::default()
    });
    assert!(
        delete_confirm_message(&hidden, Game::Poe2, &sets)
            .unwrap_or_default()
            .contains("equipped in a Socket in set 'Mapping'.")
    );
    let tree = pool_item(&Spec {
        id: 9,
        rarity: "RARE",
        name: "Tree",
        base: "Cobalt Jewel",
        jewel: true,
        specs: &[2],
        ..Spec::default()
    });
    assert!(
        delete_confirm_message(&tree, Game::Poe1, &sets)
            .unwrap_or_default()
            .contains("equipped in passive tree 'Bossing'.")
    );
}

#[test]
fn resolves_ctrl_click_slots_with_shift_and_the_active_weapon_set() {
    let rings = |slot: &str| RINGS.contains(&slot);
    assert_eq!(
        resolve_ctrl_click_slot(Some("Ring 1"), 1, false, rings).as_deref(),
        Some("Ring 1")
    );
    assert_eq!(
        resolve_ctrl_click_slot(Some("Ring 1"), 1, true, rings).as_deref(),
        Some("Ring 2")
    );
    let weapons = |slot: &str| WEAPONS.contains(&slot);
    assert_eq!(
        resolve_ctrl_click_slot(Some("Weapon 1"), 2, false, weapons).as_deref(),
        Some("Weapon 1 Swap")
    );
    assert_eq!(
        resolve_ctrl_click_slot(Some("Weapon 1"), 3, false, weapons),
        None
    );
    assert_eq!(resolve_ctrl_click_slot(None, 1, false, rings), None);
    assert_eq!(
        resolve_ctrl_click_slot(Some("Belt"), 1, true, |s| s == "Belt").as_deref(),
        Some("Belt")
    );
}

#[test]
fn names_each_change_of_an_item() {
    let headings: Vec<String> = [
        (ItemChange::Remove, None, "Ring 1"),
        (ItemChange::Equip, Some("Doom Bite"), "Ring 2"),
        (ItemChange::Equip, None, "Jewel Socket #2"),
        (ItemChange::Deactivate, None, "Flask 1"),
        (ItemChange::Activate, None, ""),
    ]
    .into_iter()
    .map(|(change, replaced, slot)| {
        comparison_heading(&ItemComparison {
            change,
            slot: slot.to_owned(),
            replaced: replaced.map(str::to_owned),
            deltas: Vec::new(),
        })
    })
    .collect();
    assert_eq!(
        headings,
        [
            "Remove from Ring 1",
            "Equip in Ring 2 (replacing Doom Bite)",
            "Equip in Jewel Socket #2",
            "Deactivate Flask 1",
            "Activate",
        ]
    );
}
