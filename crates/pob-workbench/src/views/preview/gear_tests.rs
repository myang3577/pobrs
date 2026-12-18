use pob_core::Game;

use super::preview_gear;
use crate::BuildView;
use crate::tests::loaded_state;
use crate::views::tree::jewels::TreeJewelSocketView;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A build whose item set equips a rare ring and a normal bow, and whose tree holds a jewel.
const GEAR_XML: &str = "<PathOfBuilding><Build level=\"30\" className=\"Marauder\" \
    mainSocketGroup=\"1\"/>\
    <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,2,5\"><Sockets>\
    <Socket nodeId=\"5\" itemId=\"3\"/></Sockets></Spec></Tree>\
    <Items activeItemSet=\"1\">\
    <Item id=\"1\">Rarity: RARE\nDoom Bite\nSteel Ring\n+10 to Strength</Item>\
    <Item id=\"2\">Rarity: NORMAL\nCrude Bow\nUnique ID: 4442ab\nItem Level: 1</Item>\
    <Item id=\"3\">Rarity: RARE\nRing Eye\nCrimson Jewel\n+5 to Strength</Item>\
    <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/><Slot name=\"Weapon 1\" itemId=\"2\"/>\
    </ItemSet></Items></PathOfBuilding>";

fn gear_build() -> Result<BuildView, Box<dyn std::error::Error>> {
    let state = loaded_state()?;
    state.import_build(GEAR_XML)?;
    Ok(state.build_view()?.ok_or("no build view")?)
}

/// `build` with the item `id` of the pool equipped in each of `slots`, which are all available.
fn equip(build: &mut BuildView, slots: &[(&str, u32, bool)]) -> TestResult {
    let template = build.items.first().ok_or("an equipped item")?.clone();
    build.items = slots
        .iter()
        .map(|&(slot, id, active)| {
            let mut item = template.clone();
            item.slot = slot.to_owned();
            item.id = id;
            item.active = active;
            item
        })
        .collect();
    build.equipment_slots = slots.iter().map(|(slot, ..)| (*slot).to_owned()).collect();
    let pool = build.all_items.first().ok_or("a pool item")?.clone();
    build.all_items = slots
        .iter()
        .map(|&(slot, id, _)| {
            let mut item = pool.clone();
            item.id = id;
            item.name = format!("Item in {slot}");
            item
        })
        .collect();
    build.jewel_sockets.clear();
    Ok(())
}

fn slots(build: &BuildView) -> Vec<String> {
    preview_gear(build)
        .into_iter()
        .map(|entry| entry.slot)
        .collect()
}

#[test]
fn names_items_and_tree_jewels_as_the_item_list_does() -> TestResult {
    let build = gear_build()?;
    let rows: Vec<_> = preview_gear(&build)
        .into_iter()
        .map(|entry| {
            (
                entry.key,
                entry.slot,
                entry.item.name.clone(),
                entry.tree_jewel,
            )
        })
        .collect();
    let row = |key: &str, slot: &str, name: &str, jewel| {
        (key.to_owned(), slot.to_owned(), name.to_owned(), jewel)
    };
    assert_eq!(
        rows,
        vec![
            row("slot:Weapon 1", "Weapon 1", "Crude Bow", false),
            row("slot:Ring 1", "Ring 1", "Doom Bite, Steel Ring", false),
            row("jewel:5", "Jewel 1", "Ring Eye, Crimson Jewel", true),
        ],
        "not the title, which joins the first two lines"
    );
    Ok(())
}

#[test]
fn orders_weapon_sets_then_the_slots_of_the_items_tab() -> TestResult {
    let mut build = gear_build()?;
    equip(
        &mut build,
        &[
            ("Flask 1", 1, true),
            ("Belt Abyssal Socket 2", 2, false),
            ("Belt", 3, false),
            ("Weapon 2 Swap", 4, false),
            ("Weapon 1 Swap", 5, false),
            ("Belt Abyssal Socket 1", 6, false),
            ("Helmet", 7, false),
            ("Weapon 2", 8, false),
            ("Weapon 1", 9, false),
            ("Graft 1", 10, false),
        ],
    )?;
    assert_eq!(
        slots(&build),
        [
            "Weapon 1",
            "Weapon 2",
            "Weapon 1 Swap",
            "Weapon 2 Swap",
            "Helmet",
            "Belt",
            "Belt Abyssal Socket 1",
            "Belt Abyssal Socket 2",
            "Graft 1",
            "Flask 1",
        ]
    );
    Ok(())
}

#[test]
fn skips_unavailable_slots_and_orphaned_gear_sockets() -> TestResult {
    let mut build = gear_build()?;
    equip(
        &mut build,
        &[
            ("Weapon 1", 1, false),
            ("Weapon 1 Set 3", 2, false),
            ("Gloves Abyssal Socket 1", 3, false),
            ("Weapon 1 Abyssal Socket 1", 4, false),
        ],
    )?;
    build
        .equipment_slots
        .retain(|slot| slot != "Weapon 1 Set 3");
    assert_eq!(
        slots(&build),
        ["Weapon 1", "Weapon 1 Abyssal Socket 1"],
        "the third weapon set of a build that does not use it and a socket without gloves"
    );
    Ok(())
}

#[test]
fn shows_the_third_weapon_set_after_the_swap_set_when_the_build_uses_it() -> TestResult {
    let mut build = gear_build()?;
    build.game = Game::Poe2;
    equip(
        &mut build,
        &[
            ("Helmet", 1, false),
            ("Weapon 1 Set 3", 2, false),
            ("Weapon 1 Swap", 3, false),
            ("Weapon 1", 4, false),
            ("Charm 1", 5, false),
        ],
    )?;
    assert_eq!(
        slots(&build),
        [
            "Weapon 1",
            "Weapon 1 Swap",
            "Weapon 1 Set 3",
            "Helmet",
            "Charm 1"
        ]
    );
    Ok(())
}

#[test]
fn marks_inactive_flasks_and_charms() -> TestResult {
    let mut build = gear_build()?;
    equip(
        &mut build,
        &[
            ("Flask 1", 1, true),
            ("Flask 2", 2, false),
            ("Ring 1", 3, false),
        ],
    )?;
    let inactive: Vec<_> = preview_gear(&build)
        .into_iter()
        .map(|entry| (entry.slot, entry.inactive))
        .collect();
    assert_eq!(
        inactive,
        [
            ("Ring 1".to_owned(), false),
            ("Flask 1".to_owned(), false),
            ("Flask 2".to_owned(), true),
        ]
    );
    Ok(())
}

#[test]
fn numbers_the_socketed_tree_jewels() -> TestResult {
    let mut build = gear_build()?;
    equip(&mut build, &[("Ring 1", 1, false), ("Ring 2", 2, false)])?;
    let socket = |node_id, item_id| TreeJewelSocketView {
        node_id,
        node_name: "Jewel Socket".to_owned(),
        item_id,
        item_title: None,
    };
    build.jewel_sockets = vec![socket(10, Some(2)), socket(20, None), socket(30, Some(1))];
    let jewels: Vec<_> = preview_gear(&build)
        .into_iter()
        .filter(|entry| entry.tree_jewel)
        .map(|entry| (entry.key, entry.slot, entry.item.id))
        .collect();
    assert_eq!(
        jewels,
        [
            ("jewel:10".to_owned(), "Jewel 1".to_owned(), 2),
            ("jewel:30".to_owned(), "Jewel 2".to_owned(), 1),
        ]
    );
    Ok(())
}
