//! The items of the build in the list: Ctrl+click equips, deletes with their confirmations, and the
//! editor that a double-click opens.

use gpui::{Modifiers, TestAppContext, px, size};
use pob_desktop::tabs::items::{DeleteAllItems, HoverPlace};

use super::{ITEMS_XML, ItemsShell, open_items};
use crate::support::menu::choose;

/// The row of the ring that no slot uses.
const GALE: &str = "upgrade-row-Gale Coil, Iron Ring";
/// The row of the equipped ring.
const DOOM: &str = "upgrade-row-Doom Bite, Steel Ring";

fn ctrl() -> Modifiers {
    Modifiers {
        control: true,
        ..Modifiers::default()
    }
}

fn item_ids(shell: &mut ItemsShell<'_>) -> Vec<u32> {
    shell
        .build()
        .map_or_default(|build| build.all_items.iter().map(|item| item.id).collect())
}

fn has_modal(shell: &mut ItemsShell<'_>) -> bool {
    shell
        .app
        .read_with(shell.cx, pob_desktop::DesktopApp::has_open_modal)
}

#[gpui::test]
fn show_all_items_lists_each_item_of_the_build(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_show_all", ITEMS_XML, cx) else {
        return;
    };
    shell.click("slot-Ring 1");
    shell.click("upgrade-search");
    shell.keys("x y z");
    assert!(shell.cx.debug_bounds(GALE).is_none());
    shell.choose_gear("Show all items");
    for row in [DOOM, GALE, "upgrade-row-Divine Life Flask of Staunching"] {
        shell.bounds(row);
    }
}

#[gpui::test]
fn ctrl_click_equips_a_pool_item_and_takes_it_off_again(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_pool_ctrl_click", ITEMS_XML, cx) else {
        return;
    };
    let gale = |shell: &mut ItemsShell<'_>| {
        shell.build().and_then(|build| {
            build
                .all_items
                .iter()
                .find(|item| item.id == 3)
                .and_then(|item| item.equipped_slot.clone())
        })
    };
    shell.list_build_items();
    assert_eq!(gale(&mut shell), None);
    shell.click_with(GALE, ctrl());
    let slot = gale(&mut shell);
    assert!(slot.is_some(), "Ctrl+click equips the item");
    shell.click_with(GALE, ctrl());
    assert_eq!(gale(&mut shell), None, "a second Ctrl+click takes it off");
}

#[gpui::test]
fn macos_ctrl_click_equips_a_pool_item_and_a_right_click_does_not(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_pool_macos_ctrl_click", ITEMS_XML, cx) else {
        return;
    };
    let equipped = |shell: &mut ItemsShell<'_>| {
        shell.build().is_some_and(|build| {
            build
                .all_items
                .iter()
                .any(|item| item.id == 3 && item.equipped_slot.is_some())
        })
    };
    // A right click opens the menu of the item, and Escape closes it.
    shell.right_click(GALE);
    shell.keys("escape");
    assert!(!equipped(&mut shell), "a right click does not equip");
    shell.macos_ctrl_click(GALE);
    assert!(equipped(&mut shell), "Ctrl+click equips the item");
}

#[gpui::test]
fn delete_removes_an_unused_item_and_asks_before_an_equipped_one(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_pool_delete", ITEMS_XML, cx) else {
        return;
    };
    shell.list_build_items();
    shell.click(GALE);
    shell.keys("delete");
    assert!(!has_modal(&mut shell), "an unused item deletes at once");
    assert_eq!(item_ids(&mut shell), vec![1, 2]);

    shell.click(DOOM);
    shell.keys("delete");
    assert!(has_modal(&mut shell), "an equipped item asks first");
    shell.click("item-confirm-cancel");
    assert_eq!(item_ids(&mut shell), vec![1, 2]);

    shell.click(DOOM);
    shell.keys("delete");
    shell.click("item-confirm-ok");
    assert_eq!(item_ids(&mut shell), vec![2]);
}

/// The focus of a deleted item does not go to the item that takes its place in the build.
#[gpui::test]
fn a_second_delete_key_deletes_no_other_item(cx: &mut TestAppContext) {
    let xml = ITEMS_XML.replace(
        "    <ItemSet id=\"1\">",
        "    <Item id=\"4\">Rarity: RARE\nStorm Loop\nIron Ring\n+5 to Strength</Item>\n    <ItemSet id=\"1\">",
    );
    let Some(mut shell) = open_items("items_pool_delete_twice", &xml, cx) else {
        return;
    };
    shell.list_build_items();
    shell.click(GALE);
    shell.keys("delete");
    assert_eq!(item_ids(&mut shell), vec![1, 2, 4]);
    shell.keys("delete");
    assert_eq!(item_ids(&mut shell), vec![1, 2, 4]);
}

/// In one column, the list is below the slots, so the command scrolls the page to it.
#[gpui::test]
fn show_all_items_scrolls_a_narrow_page_to_the_list(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_show_all_narrow", ITEMS_XML, cx) else {
        return;
    };
    shell.cx.simulate_resize(size(px(1000.), px(760.)));
    let page = shell.bounds("items-scroll");
    assert!(
        shell.bounds("upgrade-list").top() >= page.bottom(),
        "the list starts below the page"
    );
    shell.choose_gear("Show all items");
    for row in [DOOM, GALE] {
        let row = shell.bounds(row);
        assert!(
            row.top() >= page.top() && row.bottom() <= page.bottom(),
            "{row:?} in {page:?}"
        );
    }
}

#[gpui::test]
fn a_click_on_a_slot_after_show_all_items_lists_the_items_for_the_slot(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_show_all_slot", ITEMS_XML, cx) else {
        return;
    };
    shell.click("slot-Ring 2");
    shell.choose_gear("Show all items");
    shell.bounds("upgrade-row-Divine Life Flask of Staunching");
    // The slot is selected already, and the click still goes back to its items.
    shell.click("slot-Ring 2");
    shell.click("upgrade-equip-Gale Coil, Iron Ring");
    assert_eq!(shell.item_in("Ring 1"), Some(1));
    assert_eq!(shell.item_in("Ring 2"), Some(3));
}

#[gpui::test]
fn the_commands_delete_the_unused_items_and_all_items(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_pool_del_all", ITEMS_XML, cx) else {
        return;
    };
    shell.choose_gear("Delete items not used");
    assert_eq!(item_ids(&mut shell), vec![1, 2]);

    shell.cx.dispatch_action(DeleteAllItems);
    shell.cx.run_until_parked();
    assert!(has_modal(&mut shell));
    shell.click("item-confirm-ok");
    assert_eq!(item_ids(&mut shell), [] as [u32; 0]);
}

#[gpui::test]
fn a_double_click_opens_the_item_and_cancel_closes_it(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_pool_open", ITEMS_XML, cx) else {
        return;
    };
    shell.double_click(GALE);
    let display = shell.build().and_then(|build| build.display_item);
    assert!(
        display
            .as_ref()
            .is_some_and(|item| item.raw.contains("Gale Coil")),
        "a double-click opens the item"
    );
    assert!(shell.cx.debug_bounds("display-save").is_some());

    shell.click("display-cancel");
    assert!(shell.build().and_then(|build| build.display_item).is_none());
}

#[gpui::test]
fn add_to_build_saves_the_opened_item_as_a_new_item(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_display_save", ITEMS_XML, cx) else {
        return;
    };
    shell.cx.write_to_clipboard(gpui::ClipboardItem::new_string(
        "Rarity: RARE\nStorm Loop\nCoral Ring\n--------\n+30 to maximum Life".to_owned(),
    ));
    shell.keys("secondary-v");
    assert!(shell.build().and_then(|build| build.display_item).is_some());
    shell.click("display-save");
    let names: Vec<String> = shell.build().map_or_default(|build| {
        build
            .all_items
            .iter()
            .map(|item| item.name.clone())
            .collect()
    });
    assert!(names.iter().any(|name| name == "Storm Loop, Coral Ring"));
    assert!(shell.build().and_then(|build| build.display_item).is_none());
}

#[gpui::test]
fn dragging_a_pool_item_onto_the_shared_items_shares_it(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_share_drag", ITEMS_XML, cx) else {
        return;
    };
    // The panel of the shared items shows from the first one.
    assert!(shell.cx.debug_bounds("shared-items").is_none());
    shell.click("slot-Ring 1");
    let tab = shell.tab();
    let menu = tab.update(shell.cx, |tab, cx| {
        tab.item_menu(&HoverPlace::Slot("Ring 1".to_owned()), cx)
    });
    assert!(choose(&menu, "Add to shared items", shell.cx));
    shell.drag(GALE, "shared-items");
    let names = tab.read_with(shell.cx, |tab, _| tab.shared_item_names());
    assert_eq!(names, ["Doom Bite, Steel Ring", "Gale Coil, Iron Ring"]);
}
