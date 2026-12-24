//! Crafting as a tool of the page rail, beside the builds and the atlas trees.

use gpui::TestAppContext;
use pob_core::Game;
use pob_desktop::actions::{Save, SaveAs};
use pob_desktop::{Page, TabId, ToolId};

use super::{open_craft, open_gear, open_ring};
use crate::items::ItemsShell;

/// Whether the base picker is open.
fn picks_base(shell: &mut ItemsShell<'_>) -> bool {
    shell.cx.run_until_parked();
    shell.app.read_with(shell.cx, |app, cx| {
        app.craft_tab().read(cx).has_open_modal(cx)
    })
}

#[gpui::test]
fn the_tool_shows_the_item_and_not_the_build(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_tool", Game::Poe1, cx) else {
        return;
    };
    assert_eq!(shell.active_page(), Some(Page::Crafting));
    assert!(shell.paints("crafting-name"));
    assert!(!shell.paints("header-build-name"));
    assert!(
        !shell.paints("sidebar-pin-bar"),
        "the stats list is of the build"
    );
    let title = shell.cx.window_title().unwrap_or_default();
    assert!(title.starts_with("Steel Ring · "), "{title}");

    shell.click("craft-method-Orb of Alchemy");
    let crafted = shell.craft_mods();
    shell.click("rail-item-gear");
    assert_eq!(shell.active_page(), Some(Page::Tab(TabId::Items)));
    assert!(shell.paints("header-build-name"));
    assert!(shell.paints("sidebar-pin-bar"));
    shell.click("rail-item-crafting");
    assert_eq!(shell.craft_mods(), crafted, "the tool keeps its item");
}

#[gpui::test]
fn undo_and_redo_act_on_the_open_tool(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_tool_undo", Game::Poe1, cx) else {
        return;
    };
    shell.click("craft-method-Orb of Alchemy");
    let crafted = shell.craft_mods();
    assert_ne!(crafted, Vec::<String>::new());

    shell.keys("secondary-z");
    assert_eq!(shell.craft_mods(), Vec::<String>::new());
    shell.click("header-redo");
    assert_eq!(shell.craft_mods(), crafted);
    shell.keys("secondary-z");
    assert_eq!(shell.craft_mods(), Vec::<String>::new());
    shell.keys("secondary-shift-z");
    assert_eq!(shell.craft_mods(), crafted);

    shell.click("rail-item-gear");
    shell.keys("secondary-z");
    assert_eq!(shell.craft_mods(), crafted, "the undo was for the build");
}

#[gpui::test]
fn mod_o_opens_the_base_picker_and_the_item_is_no_unsaved_work(cx: &mut TestAppContext) {
    let Some(mut shell) = open_craft("craft_tool_open", Game::Poe1, cx) else {
        return;
    };
    shell.keys("secondary-o");
    shell.keys("s t e e l enter");
    shell.click("craft-method-Orb of Alchemy");
    let dirty = shell
        .app
        .read_with(shell.cx, |app, cx| app.is_tool_dirty(ToolId::Crafting, cx));
    assert!(!dirty, "the item has no file to save");
    assert!(!shell.paints("rail-dirty-crafting"));
}

#[gpui::test]
fn the_base_picker_waits_for_the_data_on_the_first_visit(cx: &mut TestAppContext) {
    let Some(mut shell) = open_gear("craft_tool_first", Game::Poe1, cx) else {
        return;
    };
    shell.app.update_in(shell.cx, |app, window, cx| {
        app.open_tool_home(ToolId::Crafting, window, cx);
    });
    assert!(picks_base(&mut shell));
    shell.keys("s t e e l enter");
    assert_eq!(shell.craft_mods(), Vec::<String>::new());
    assert!(!picks_base(&mut shell), "it opens one time");
}

#[gpui::test]
fn the_base_picker_does_not_open_over_another_page(cx: &mut TestAppContext) {
    let Some(mut shell) = open_gear("craft_tool_left", Game::Poe1, cx) else {
        return;
    };
    shell.app.update_in(shell.cx, |app, window, cx| {
        app.open_tool_home(ToolId::Crafting, window, cx);
        app.select_tab(TabId::Items, cx);
    });
    assert!(!picks_base(&mut shell));
    shell.click("rail-item-crafting");
    assert!(shell.paints("craft-start-base"));
    assert!(!picks_base(&mut shell));
}

#[gpui::test]
fn each_game_keeps_its_item_and_the_open_tool(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_tool_games", Game::Poe1, cx) else {
        return;
    };
    shell.click("craft-method-Orb of Alchemy");
    let crafted = shell.craft_mods();
    shell.click("rail-game-poe2");
    assert_ne!(shell.active_page(), Some(Page::Crafting));
    shell.click("rail-game-poe1");
    assert_eq!(shell.active_page(), Some(Page::Crafting));
    assert_eq!(shell.craft_mods(), crafted);
}

#[gpui::test]
fn the_tool_offers_no_save(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_tool_save", Game::Poe1, cx) else {
        return;
    };
    shell.click("craft-method-Orb of Alchemy");
    let saves = |shell: &mut ItemsShell<'_>| {
        shell.cx.update(|window, cx| {
            [
                window.is_action_available(&Save, cx),
                window.is_action_available(&SaveAs, cx),
            ]
        })
    };
    assert_eq!(saves(&mut shell), [false, false]);
    shell.click("rail-item-gear");
    assert_eq!(saves(&mut shell), [true, true]);
}
