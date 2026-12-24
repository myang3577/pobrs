//! The items of the build: the loadout filter, Ctrl+click equips, deletes with their
//! confirmations, and the editor that a double-click opens.

use gpui::{Modifiers, TestAppContext};

use super::{ITEMS_XML, ItemsShell, open_items};
use crate::support::menu::choose;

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
fn the_list_shows_the_items_that_no_slot_uses_until_another_filter(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_pool_filter", ITEMS_XML, cx) else {
        return;
    };
    assert!(shell.cx.debug_bounds("pool-row-3").is_some());
    assert!(shell.cx.debug_bounds("pool-row-1").is_none());
    shell.click_with("pool-row-3", ctrl());
    assert!(shell.cx.debug_bounds("pool-row-3").is_none());

    shell.choose_pool_filter("Any loadout");
    assert!(shell.cx.debug_bounds("pool-row-1").is_some());
    assert!(shell.cx.debug_bounds("pool-row-3").is_some());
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
    shell.choose_pool_filter("Any loadout");
    assert_eq!(gale(&mut shell), None);
    shell.click_with("pool-row-3", ctrl());
    let slot = gale(&mut shell);
    assert!(slot.is_some(), "Ctrl+click equips the item");
    shell.click_with("pool-row-3", ctrl());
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
    shell.right_click("pool-row-3");
    shell.keys("escape");
    assert!(!equipped(&mut shell), "a right click does not equip");
    shell.macos_ctrl_click("pool-row-3");
    assert!(equipped(&mut shell), "Ctrl+click equips the item");
}

#[gpui::test]
fn delete_removes_an_unused_item_and_asks_before_an_equipped_one(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_pool_delete", ITEMS_XML, cx) else {
        return;
    };
    shell.choose_pool_filter("Any loadout");
    shell.click("pool-delete-3");
    assert!(!has_modal(&mut shell), "an unused item deletes at once");
    assert_eq!(item_ids(&mut shell), vec![1, 2]);

    shell.click("pool-delete-1");
    assert!(has_modal(&mut shell), "an equipped item asks first");
    shell.click("item-confirm-cancel");
    assert_eq!(item_ids(&mut shell), vec![1, 2]);

    shell.click("pool-delete-1");
    shell.click("item-confirm-ok");
    assert_eq!(item_ids(&mut shell), vec![2]);
}

#[gpui::test]
fn the_menu_deletes_the_unused_items_and_all_items(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_pool_del_all", ITEMS_XML, cx) else {
        return;
    };
    let tab = shell.tab();
    let menu = tab.update(shell.cx, |tab, cx| tab.pool_menu(cx));
    assert!(choose(&menu, "Delete unused", shell.cx));
    shell.cx.run_until_parked();
    assert_eq!(item_ids(&mut shell), vec![1, 2]);

    assert!(choose(&menu, "Delete all", shell.cx));
    assert!(has_modal(&mut shell));
    shell.click("item-confirm-ok");
    assert_eq!(item_ids(&mut shell), [] as [u32; 0]);
}

#[gpui::test]
fn a_double_click_opens_the_item_and_cancel_closes_it(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_pool_open", ITEMS_XML, cx) else {
        return;
    };
    shell.double_click("pool-row-3");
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
    let from = shell.bounds("pool-row-3").center();
    let to = shell.bounds("shared-items").center();
    let left = gpui::MouseButton::Left;
    shell
        .cx
        .simulate_mouse_down(from, left, Modifiers::default());
    shell.cx.simulate_mouse_move(
        gpui::point(from.x + gpui::px(20.), from.y),
        left,
        Modifiers::default(),
    );
    shell.cx.simulate_mouse_move(to, left, Modifiers::default());
    shell.cx.simulate_mouse_up(to, left, Modifiers::default());
    shell.cx.run_until_parked();
    let tab = shell.tab();
    let names = tab.read_with(shell.cx, |tab, _| tab.shared_item_names());
    assert_eq!(names, ["Gale Coil, Iron Ring"]);
}
