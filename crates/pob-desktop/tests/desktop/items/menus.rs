//! The menus of the page: of a slot, an item that no slot uses, a shared item, the display item
//! card, and a database row, the "..." menu of the gear, and "Add an item".

use gpui::{ClipboardItem, Context, TestAppContext};
use pob_desktop::tabs::items::{HoverPlace, ItemsTab};
use rubigo::MenuItem;

use super::upgrades::{browser, with_uniques};
use super::{ITEMS_XML, ItemsShell, open_items, open_items_with};
use crate::support::menu::{choose, labels};

fn menu(shell: &mut ItemsShell<'_>, place: &HoverPlace) -> Vec<MenuItem> {
    let tab = shell.tab();
    tab.update(shell.cx, |tab, cx| tab.item_menu(place, cx))
}

fn copied(shell: &mut ItemsShell<'_>) -> Option<String> {
    shell.cx.read_from_clipboard().and_then(|item| item.text())
}

fn item_count(shell: &mut ItemsShell<'_>) -> usize {
    shell.build().map_or(0, |build| build.all_items.len())
}

const ITEM_ENTRIES: [&str; 11] = [
    "Edit",
    "Unequip",
    "|",
    "Copy",
    "Duplicate",
    "Add to shared items",
    "Search trade",
    "|",
    "Open wiki page",
    "|",
    "Delete",
];

#[gpui::test]
fn the_menu_of_a_slot_edits_unequips_and_opens_the_wiki(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_slot_menu", ITEMS_XML, cx) else {
        return;
    };
    assert!(menu(&mut shell, &HoverPlace::Slot("Amulet".to_owned())).is_empty());
    let items = menu(&mut shell, &HoverPlace::Slot("Ring 1".to_owned()));
    assert_eq!(labels(&items), ITEM_ENTRIES);
    assert_eq!(items[0].shortcut_label(), Some("E"));
    assert!(items[10].is_danger());

    assert!(choose(&items, "Open wiki page", shell.cx));
    assert_eq!(
        shell.cx.opened_url().as_deref(),
        Some("https://www.poewiki.net/wiki/Steel_Ring")
    );
    assert!(choose(&items, "Edit", shell.cx));
    assert!(shell.display_raw().contains("Doom Bite"));
    assert!(choose(&items, "Unequip", shell.cx));
    assert_eq!(shell.item_in("Ring 1"), None);
}

#[gpui::test]
fn the_menu_of_an_unused_item_equips_copies_duplicates_and_deletes(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_unused_menu", ITEMS_XML, cx) else {
        return;
    };
    let items = menu(&mut shell, &HoverPlace::Pool(3));
    let mut entries = ITEM_ENTRIES;
    entries[1] = "Equip in Weapon 1";
    assert_eq!(labels(&items), entries);
    assert!(
        items[1]
            .shortcut_label()
            .is_some_and(|key| key.ends_with("Click"))
    );

    assert!(choose(&items, "Equip in Weapon 1", shell.cx));
    let equipped = |shell: &mut ItemsShell<'_>| {
        shell.build().and_then(|build| {
            let item = build.all_items.iter().find(|item| item.id == 3)?;
            item.equipped_slot.clone()
        })
    };
    assert!(equipped(&mut shell).is_some());
    let items = menu(&mut shell, &HoverPlace::Pool(3));
    assert_eq!(items[1].label(), Some("Unequip"));
    assert!(choose(&items, "Unequip", shell.cx));
    assert_eq!(equipped(&mut shell), None);

    assert!(choose(&items, "Copy", shell.cx));
    assert!(copied(&mut shell).is_some_and(|text| text.contains("Gale Coil")));
    assert!(choose(&items, "Duplicate", shell.cx));
    assert_eq!(item_count(&mut shell), 4);
    assert!(choose(&items, "Delete", shell.cx));
    assert_eq!(item_count(&mut shell), 3, "an unused item deletes at once");
}

#[gpui::test]
fn the_menu_of_a_shared_item_adds_it_to_the_build(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_shared_menu", ITEMS_XML, cx) else {
        return;
    };
    assert!(choose(
        &menu(&mut shell, &HoverPlace::Pool(3)),
        "Add to shared items",
        shell.cx
    ));
    // The shared items file numbers its items from 1.
    let items = menu(&mut shell, &HoverPlace::Shared(1));
    assert_eq!(
        labels(&items),
        [
            "Edit",
            "Add to build",
            "|",
            "Copy",
            "Search trade",
            "|",
            "Open wiki page",
            "|",
            "Delete"
        ]
    );
    assert!(choose(&items, "Add to build", shell.cx));
    assert_eq!(item_count(&mut shell), 4);
    assert!(choose(&items, "Open wiki page", shell.cx));
    assert_eq!(
        shell.cx.opened_url().as_deref(),
        Some("https://www.poewiki.net/wiki/Iron_Ring")
    );
}

#[gpui::test]
fn the_menu_of_the_display_item_copies_and_shares_it(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_display_menu", ITEMS_XML, cx) else {
        return;
    };
    let display_menu = |shell: &mut ItemsShell<'_>| {
        let tab = shell.tab();
        tab.update(
            shell.cx,
            |tab: &mut ItemsTab, cx: &mut Context<ItemsTab>| tab.display_item_menu(cx),
        )
    };
    assert!(display_menu(&mut shell).is_empty());
    shell.click("slot-Ring 1");
    shell.double_click("upgrade-row-Gale Coil, Iron Ring");
    let items = display_menu(&mut shell);
    assert_eq!(
        labels(&items),
        [
            "Edit",
            "|",
            "Copy",
            "Add to shared items",
            "Search trade",
            "|",
            "Open wiki page"
        ]
    );
    assert!(choose(&items, "Copy", shell.cx));
    assert!(copied(&mut shell).is_some_and(|text| text.contains("Gale Coil")));
}

#[gpui::test]
fn the_menu_of_an_upgrade_adds_equips_and_opens_the_wiki(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_database_menu", ITEMS_XML, with_uniques, cx)
    else {
        return;
    };
    shell.click("slot-Ring 2");
    let items = browser(&mut shell).update(shell.cx, |upgrades, cx| {
        let row = upgrades.rows().last().copied();
        row.map_or_default(|row| upgrades.row_menu(row, cx))
    });
    assert_eq!(
        labels(&items),
        [
            "Edit",
            "Add to build",
            "Equip in Ring 2",
            "|",
            "Copy",
            "|",
            "Open wiki page"
        ]
    );
    assert!(choose(&items, "Open wiki page", shell.cx));
    assert_eq!(
        shell.cx.opened_url().as_deref(),
        Some("https://www.poewiki.net/wiki/The_Taming")
    );
    assert!(choose(&items, "Equip in Ring 2", shell.cx));
    assert!(shell.build().is_some_and(|build| {
        build
            .items
            .iter()
            .any(|item| item.slot == "Ring 2" && item.title.starts_with("The Taming"))
    }));

    // A right click opens the menu, whose second entry adds the item to the build.
    let count = item_count(&mut shell);
    shell.click("slot-Body Armour");
    shell.right_click("upgrade-row-Kaom's Heart, Glorious Plate");
    shell.keys("down down enter");
    assert_eq!(item_count(&mut shell), count + 1);
}

#[gpui::test]
fn the_more_menu_of_the_gear_has_the_commands_for_all_items(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_gear_menu", ITEMS_XML, cx) else {
        return;
    };
    let tab = shell.tab();
    let gear_menu = |shell: &mut ItemsShell<'_>| tab.update(shell.cx, |tab, cx| tab.gear_menu(cx));
    let items = gear_menu(&mut shell);
    assert_eq!(
        labels(&items),
        [
            "New gear set",
            "Manage gear sets…",
            "|",
            "Trade for these items…",
            "Show all items",
            "Sort items",
            "|",
            "Delete items not used"
        ]
    );
    assert!(
        items
            .iter()
            .all(|item| item.label().is_none() || !item.is_disabled())
    );
    shell.double_click("slot-Ring 1");
    let show_all_is_off = gear_menu(&mut shell)
        .iter()
        .any(|item| item.label() == Some("Show all items") && item.is_disabled());
    assert!(show_all_is_off, "the editor takes the place of the list");
    shell.click("display-cancel");
    shell.choose_gear("Delete items not used");
    let delete = gear_menu(&mut shell).pop();
    assert!(
        delete.is_some_and(|item| item.is_disabled()),
        "each item is used"
    );
}

#[gpui::test]
fn the_list_of_the_gear_sets_shows_from_two_sets(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_gear_sets", ITEMS_XML, cx) else {
        return;
    };
    assert!(shell.cx.debug_bounds("gear-set").is_none());
    shell.choose_gear("New gear set");
    shell.bounds("gear-set");
    assert_eq!(shell.item_in("Ring 1"), None, "the new set is empty");
    let names: Vec<String> = shell.build().map_or_default(|build| {
        let sets = build.sets.item_sets.into_iter();
        sets.map(|set| set.title).collect()
    });
    assert!(names.iter().any(|name| name == "New gear set"), "{names:?}");

    shell.keys("secondary-z");
    assert!(shell.cx.debug_bounds("gear-set").is_none());
    assert_eq!(shell.item_in("Ring 1"), Some(1));
}

#[gpui::test]
fn add_an_item_pastes_makes_or_writes_one(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_add_menu", ITEMS_XML, cx) else {
        return;
    };
    let tab = shell.tab();
    let items = tab.update(shell.cx, |_, cx| ItemsTab::add_menu(cx));
    assert_eq!(
        labels(&items),
        ["Paste an item", "Make one from a base", "Write one by hand"]
    );
    // The button opens the menu, and its first entry pastes.
    shell.cx.write_to_clipboard(ClipboardItem::new_string(
        "Rarity: RARE\nStorm Loop\nCoral Ring\n--------\n+30 to maximum Life".to_owned(),
    ));
    shell.click("add-item");
    shell.keys("down enter");
    assert!(shell.display_raw().contains("Storm Loop"));
}
