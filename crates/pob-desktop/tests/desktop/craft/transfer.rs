//! The way of an item from the build to the Crafting page and back.

use gpui::TestAppContext;
use pob_core::Game;
use pob_desktop::Page;
use pob_desktop::actions::Redo;
use pob_desktop::tabs::craft::{AddToBuild, ReplaceInBuild, RestartCraft};
use pob_desktop::tabs::items::HoverPlace;

use super::{open_craft, open_gear, open_ring};
use crate::items::ItemsShell;
use crate::support::menu::choose;

fn raw_items(shell: &mut ItemsShell<'_>) -> Vec<(u32, String)> {
    let items = shell.build().map_or_default(|build| build.all_items);
    items.into_iter().map(|item| (item.id, item.raw)).collect()
}

#[gpui::test]
fn the_gear_page_opens_an_item_in_craft_and_the_item_goes_back(cx: &mut TestAppContext) {
    let Some(mut shell) = open_gear("craft_transfer", Game::Poe1, cx) else {
        return;
    };
    let tab = shell.tab();
    let menu = |shell: &mut ItemsShell<'_>, place: &HoverPlace| {
        tab.update(shell.cx, |tab, cx| tab.item_menu(place, cx))
    };
    let unique = menu(&mut shell, &HoverPlace::Pool(2));
    let entry = unique
        .iter()
        .find(|entry| entry.label() == Some("Open in Crafting"));
    assert!(entry.is_some_and(rubigo::MenuItem::is_disabled));

    let items = menu(&mut shell, &HoverPlace::Slot("Ring 1".to_owned()));
    assert!(choose(&items, "Open in Crafting", shell.cx));
    assert_eq!(shell.active_page(), Some(Page::Crafting));
    assert_eq!(shell.craft_mods(), ["Life1", "Strength1"]);
    assert!(shell.paints("craft-unknown-lines"));

    shell.click("craft-method-Exalted Orb");
    assert_eq!(shell.craft_mods().len(), 3);
    shell.cx.dispatch_action(ReplaceInBuild);
    let replaced = raw_items(&mut shell);
    assert_eq!(replaced.len(), 2);
    assert!(
        replaced.iter().any(|(id, raw)| *id == 1
            && raw.contains("Accuracy Rating")
            && raw.lines().count() > 7),
        "the item has the new modifier and keeps its unknown line: {replaced:?}"
    );
    shell.cx.dispatch_action(AddToBuild);
    assert_eq!(raw_items(&mut shell).len(), 3);
}

#[gpui::test]
fn the_craft_page_lists_the_items_of_the_build(cx: &mut TestAppContext) {
    let Some(mut shell) = open_craft("craft_take", Game::Poe1, cx) else {
        return;
    };
    shell.click("craft-start-build");
    assert!(shell.paints("craft-build-item-row-1"));
    assert!(!shell.paints("craft-build-item-row-2"), "no unique items");
    shell.keys("enter");
    assert_eq!(shell.craft_mods(), ["Life1", "Strength1"]);
}

#[gpui::test]
fn a_build_item_asks_before_it_drops_an_item_with_a_history(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_drop", Game::Poe1, cx) else {
        return;
    };
    shell.click("craft-method-Orb of Alchemy");
    let crafted = shell.craft_mods();
    let open_in_craft = |shell: &mut ItemsShell<'_>| {
        let tab = shell.tab();
        let items = tab.update(shell.cx, |tab, cx| {
            tab.item_menu(&HoverPlace::Slot("Ring 1".to_owned()), cx)
        });
        assert!(choose(&items, "Open in Crafting", shell.cx));
    };
    open_in_craft(&mut shell);
    assert_eq!(
        shell.craft_mods(),
        crafted,
        "the item stays until the user answers"
    );
    shell.click("craft-drop-cancel");
    assert!(!shell.paints("craft-drop-ok"));
    assert_eq!(shell.craft_mods(), crafted);
    assert_eq!(shell.craft_steps().len(), 1);

    shell.cx.dispatch_action(RestartCraft);
    assert_eq!(shell.craft_mods(), Vec::<String>::new());
    open_in_craft(&mut shell);
    shell.click("craft-drop-cancel");
    shell.cx.dispatch_action(Redo);
    assert_eq!(
        shell.craft_mods(),
        crafted,
        "the undone step is still there"
    );

    open_in_craft(&mut shell);
    shell.click("craft-drop-ok");
    assert!(!shell.paints("craft-drop-ok"));
    assert_eq!(shell.craft_mods(), ["Life1", "Strength1"]);

    open_in_craft(&mut shell);
    assert!(!shell.paints("craft-drop-ok"), "there are no steps to undo");
}
