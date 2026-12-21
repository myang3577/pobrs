//! The item databases: the search, the filters, and Ctrl+click, which adds and equips an item.

use std::path::PathBuf;

use gpui::{Modifiers, TestAppContext, point, px};
use pob_build::ImportTarget;
use pob_core::Game;
use pob_data_gen::game_data::UniqueItemDef;
use pob_desktop::TabId;
use pob_desktop::tabs::items::database::DatabaseBrowser;
use pob_fixtures::{DesktopFixture, desktop_game_data, desktop_tree};
use pob_session::views::items::database::DatabaseKind;

use super::{ITEMS_XML, ItemsShell, open_items_with, write_both_games};

fn unique(name: &str, base: &str, item_type: &str, req_level: u32) -> UniqueItemDef {
    UniqueItemDef {
        name: name.to_owned(),
        base_name: base.to_owned(),
        item_type: item_type.to_owned(),
        raw: format!("Rarity: UNIQUE\n{name}\n{base}\n--------\n+10 to maximum Life"),
        league: None,
        source: None,
        req_level,
        req_str: 0,
        req_dex: 0,
        req_int: 0,
    }
}

/// Game data with 3 uniques for `PoE` 1.
pub(crate) fn with_uniques(fixture: &DesktopFixture) -> PathBuf {
    let dir = fixture.root().join("data");
    let (tree, data) = (desktop_tree(Game::Poe1), desktop_game_data(Game::Poe1));
    assert!(
        tree.is_ok() && data.is_ok(),
        "the test tree and game data load"
    );
    let (Ok(tree), Ok(mut data)) = (tree, data) else {
        return write_both_games(fixture);
    };
    data.uniques = vec![
        unique("Andvarius", "Gold Ring", "Ring", 1),
        unique("Kaom's Heart", "Glorious Plate", "Body Armour", 68),
        unique("The Taming", "Prismatic Ring", "Ring", 30),
    ];
    assert!(
        fixture
            .write_game_data_with_tree("data", &tree, &data)
            .is_ok()
    );
    assert!(fixture.write_game_data(Game::Poe2, "data").is_ok());
    dir
}

fn rows(shell: &mut ItemsShell<'_>) -> Vec<String> {
    let tab = shell.tab();
    let database = tab.read_with(shell.cx, |tab, _| tab.database().clone());
    database.read_with(shell.cx, |database: &DatabaseBrowser, _| {
        database
            .rows(DatabaseKind::Unique)
            .iter()
            .map(|item| item.name.clone())
            .collect()
    })
}

#[gpui::test]
fn the_search_filters_the_uniques_and_ctrl_click_adds_and_equips(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_database", ITEMS_XML, with_uniques, cx) else {
        return;
    };
    assert_eq!(
        rows(&mut shell),
        ["Andvarius", "Kaom's Heart", "The Taming"]
    );

    shell.click("db-search-Unique");
    shell.keys("t a m i n g");
    assert_eq!(rows(&mut shell), ["The Taming"]);

    let ctrl = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    shell.click_with("db-row-Unique-The Taming, Prismatic Ring", ctrl);
    let added = shell.build().is_some_and(|build| {
        build
            .all_items
            .iter()
            .any(|item| item.name == "The Taming, Prismatic Ring")
    });
    assert!(added, "Ctrl+click adds the unique to the build");
}

/// Tab moves the focus along the rows; Ctrl+C copies the focused row like a hovered one.
#[gpui::test]
fn ctrl_c_copies_the_focused_database_row(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_database_focus", ITEMS_XML, with_uniques, cx)
    else {
        return;
    };
    shell.click("db-row-Unique-Andvarius, Gold Ring");
    shell
        .cx
        .simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::default());
    shell.keys("tab secondary-c");
    let tab = shell.tab();
    let status = tab.read_with(shell.cx, |tab, _| tab.clipboard_status().map(str::to_owned));
    assert_eq!(
        status.as_deref(),
        Some("Copied item: Kaom's Heart"),
        "the next row has the focus"
    );
}

#[gpui::test]
fn macos_ctrl_click_adds_a_unique_to_the_build(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with(
        "items_database_macos_ctrl_click",
        ITEMS_XML,
        with_uniques,
        cx,
    ) else {
        return;
    };
    let added = |shell: &mut ItemsShell<'_>| {
        shell.build().is_some_and(|build| {
            build
                .all_items
                .iter()
                .any(|item| item.name == "The Taming, Prismatic Ring")
        })
    };
    let row = "db-row-Unique-The Taming, Prismatic Ring";
    // A right click opens the menu of the item, and Escape closes it.
    shell.right_click(row);
    shell.keys("escape");
    assert!(!added(&mut shell), "a right click adds nothing");
    shell.macos_ctrl_click(row);
    assert!(added(&mut shell), "Ctrl+click adds the unique to the build");
}

#[gpui::test]
fn ctrl_f_focuses_the_search_of_the_database(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_database_find", ITEMS_XML, with_uniques, cx)
    else {
        return;
    };
    shell.keys("secondary-f");
    shell.keys("a n d");
    assert_eq!(rows(&mut shell), ["Andvarius"]);
}

fn ranking(shell: &mut ItemsShell<'_>) -> (String, bool) {
    let tab = shell.tab();
    let database = tab.read_with(shell.cx, |tab, _| tab.database().clone());
    database.read_with(shell.cx, |database: &DatabaseBrowser, _| {
        (
            database.unique_sort_stat().to_owned(),
            database.is_ranking(DatabaseKind::Unique),
        )
    })
}

#[gpui::test]
fn the_unique_ranking_runs_only_while_the_uniques_show(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_database_rank", ITEMS_XML, with_uniques, cx)
    else {
        return;
    };
    shell.click("db-sort-Unique");
    shell.keys("down enter");
    assert_eq!(ranking(&mut shell), ("FullDPS".to_owned(), true));

    shell
        .app
        .update(shell.cx, |app, cx| app.select_tab(TabId::Tree, cx));
    shell.cx.run_until_parked();
    assert_eq!(ranking(&mut shell), ("FullDPS".to_owned(), false));
    shell.session.update(shell.cx, |session, cx| {
        session.run_edit(|session| session.equip_pool_item(3, "Ring 2"), cx);
    });
    shell.cx.run_until_parked();
    assert_eq!(
        ranking(&mut shell),
        ("FullDPS".to_owned(), false),
        "a build edit does not rank the hidden uniques"
    );

    shell
        .app
        .update(shell.cx, |app, cx| app.select_tab(TabId::Items, cx));
    shell.cx.run_until_parked();
    assert_eq!(ranking(&mut shell), ("FullDPS".to_owned(), true));

    shell.session.update(shell.cx, |session, cx| {
        session.import_build(ITEMS_XML.to_owned(), ImportTarget::New, None, cx);
    });
    shell.cx.run_until_parked();
    assert_eq!(
        ranking(&mut shell),
        (String::new(), false),
        "a new build sorts the uniques by name"
    );
}
