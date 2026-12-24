//! The upgrades of the selected slot: the sources, the search, the filters, the order, and what
//! equips an item.

use std::path::PathBuf;

use gpui::{Entity, Modifiers, ScrollDelta, ScrollEvent, TestAppContext, point, px, size};
use pob_build::ImportTarget;
use pob_core::Game;
use pob_data_gen::game_data::UniqueItemDef;
use pob_desktop::TabId;
use pob_desktop::tabs::items::upgrades::{UpgradeBrowser, UpgradeSort};
use pob_fixtures::{DesktopFixture, desktop_game_data, desktop_tree};
use pob_session::views::items::database::DatabaseKind;
use pob_session::views::items::database::upgrades::UpgradeSource;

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
    write_uniques(
        fixture,
        vec![
            unique("Andvarius", "Gold Ring", "Ring", 1),
            unique("Kaom's Heart", "Glorious Plate", "Body Armour", 68),
            unique("The Taming", "Prismatic Ring", "Ring", 30),
        ],
    )
}

/// Game data with 500 uniques for `PoE` 1.
fn with_many_uniques(fixture: &DesktopFixture) -> PathBuf {
    let uniques = (0..500)
        .map(|at| unique(&format!("Unique {at:03}"), "Gold Ring", "Ring", 1))
        .collect();
    write_uniques(fixture, uniques)
}

/// Game data with `uniques` for `PoE` 1.
fn write_uniques(fixture: &DesktopFixture, uniques: Vec<UniqueItemDef>) -> PathBuf {
    let dir = fixture.root().join("data");
    let (tree, data) = (desktop_tree(Game::Poe1), desktop_game_data(Game::Poe1));
    assert!(
        tree.is_ok() && data.is_ok(),
        "the test tree and game data load"
    );
    let (Ok(tree), Ok(mut data)) = (tree, data) else {
        return write_both_games(fixture);
    };
    data.uniques = uniques;
    assert!(
        fixture
            .write_game_data_with_tree("data", &tree, &data)
            .is_ok()
    );
    assert!(fixture.write_game_data(Game::Poe2, "data").is_ok());
    dir
}

/// The upgrades of the page.
pub(crate) fn browser(shell: &mut ItemsShell<'_>) -> Entity<UpgradeBrowser> {
    let tab = shell.tab();
    tab.read_with(shell.cx, |tab, _| tab.upgrades().clone())
}

/// The names of the listed items of `source`.
fn rows(shell: &mut ItemsShell<'_>, source: UpgradeSource) -> Vec<String> {
    browser(shell).read_with(shell.cx, |upgrades, _| {
        let items = upgrades.items(source).into_iter();
        items.map(|item| item.name.clone()).collect()
    })
}

fn has_item(shell: &mut ItemsShell<'_>, name: &str) -> bool {
    shell
        .build()
        .is_some_and(|build| build.all_items.iter().any(|item| item.name == name))
}

const UNIQUES: UpgradeSource = UpgradeSource::Database(DatabaseKind::Unique);

#[gpui::test]
fn the_list_has_the_items_that_fit_the_selected_slot(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_upgrades", ITEMS_XML, with_uniques, cx) else {
        return;
    };
    shell.click("slot-Ring 1");
    // The equipped Doom Bite is no upgrade. The base of the flask is not in the test data, so it
    // fits each slot. The items that the player has come first until the changes are there.
    assert_eq!(
        rows(&mut shell, UpgradeSource::All),
        [
            "Divine Life Flask of Staunching",
            "Gale Coil",
            "Andvarius",
            "The Taming"
        ]
    );
    shell.hover("slot-Body Armour");
    shell.click("slot-Body Armour");
    assert_eq!(rows(&mut shell, UNIQUES), ["Kaom's Heart"]);
    shell.pick("upgrade-from", "in");
    assert_eq!(rows(&mut shell, UNIQUES), [] as [String; 0]);
    shell.hover("slot-Ring 1");
    shell.click("slot-Ring 1");
    assert_eq!(rows(&mut shell, UNIQUES), [] as [String; 0]);
    assert!(rows(&mut shell, UpgradeSource::Build).contains(&"Gale Coil".to_owned()));
}

/// One source shows only its own items, and the others stay hidden for each slot.
#[gpui::test]
fn the_source_shows_only_its_items(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_upgrade_from", ITEMS_XML, with_uniques, cx) else {
        return;
    };
    shell.click("slot-Ring 1");
    let all = rows(&mut shell, UpgradeSource::All).len();
    for (typed, source) in [
        ("in", UpgradeSource::Build),
        ("uni", UNIQUES),
        ("rare", UpgradeSource::Database(DatabaseKind::Rare)),
        ("trade", UpgradeSource::Trade),
    ] {
        shell.pick("upgrade-from", typed);
        let shown = rows(&mut shell, UpgradeSource::All);
        assert_eq!(shown, rows(&mut shell, source), "{source:?}");
    }
    shell.pick("upgrade-from", "all");
    assert_eq!(rows(&mut shell, UpgradeSource::All).len(), all);
}

#[gpui::test]
fn the_slot_filter_shows_the_items_of_every_slot(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_upgrades_any", ITEMS_XML, with_uniques, cx) else {
        return;
    };
    shell.click("upgrade-filters");
    shell.pick("upgrade-slot", "any");
    assert_eq!(
        rows(&mut shell, UNIQUES),
        ["Andvarius", "Kaom's Heart", "The Taming"]
    );
    shell.click("upgrade-equip-Kaom's Heart, Glorious Plate");
    assert!(shell.item_in("Body Armour").is_some());
    shell.click("upgrade-filters-clear");
    assert!(rows(&mut shell, UNIQUES).is_empty(), "Weapon 1 has none");
}

#[gpui::test]
fn the_search_filters_the_upgrades_and_ctrl_click_equips_one(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_upgrade_search", ITEMS_XML, with_uniques, cx)
    else {
        return;
    };
    shell.click("slot-Ring 1");
    shell.click("upgrade-search");
    shell.keys("t a m i n g");
    assert_eq!(rows(&mut shell, UpgradeSource::All), ["The Taming"]);

    let ctrl = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    shell.click_with("upgrade-row-The Taming, Prismatic Ring", ctrl);
    assert!(
        has_item(&mut shell, "The Taming, Prismatic Ring"),
        "Ctrl+click adds the unique to the build"
    );
}

#[gpui::test]
fn a_double_click_opens_an_upgrade_in_the_editor(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_upgrade_open", ITEMS_XML, with_uniques, cx) else {
        return;
    };
    shell.click("slot-Ring 1");
    shell.double_click("upgrade-row-The Taming, Prismatic Ring");
    assert!(shell.display_raw().contains("The Taming"));
    assert!(!has_item(&mut shell, "The Taming, Prismatic Ring"));
}

#[gpui::test]
fn a_hovered_upgrade_shows_its_card(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_upgrade_card", ITEMS_XML, with_uniques, cx) else {
        return;
    };
    shell.click("slot-Ring 1");
    assert!(shell.cx.debug_bounds("item-card-base-Gold Ring").is_none());
    shell.hover("upgrade-row-Andvarius, Gold Ring");
    assert!(shell.cx.debug_bounds("item-card-base-Gold Ring").is_some());
}

/// Tab moves the focus along the rows; Ctrl+C copies the focused row like a hovered one.
#[gpui::test]
fn mod_c_copies_the_focused_upgrade(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_upgrade_focus", ITEMS_XML, with_uniques, cx)
    else {
        return;
    };
    shell.click("slot-Ring 1");
    shell.click("upgrade-row-Andvarius, Gold Ring");
    shell
        .cx
        .simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::default());
    // The Equip button of the row is between the 2 rows.
    shell.keys("tab tab secondary-c");
    let tab = shell.tab();
    let status = tab.read_with(shell.cx, |tab, _| tab.clipboard_status().map(str::to_owned));
    assert_eq!(
        status.as_deref(),
        Some("Copied item: The Taming"),
        "the next row has the focus"
    );
}

#[gpui::test]
fn macos_ctrl_click_equips_an_upgrade(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with(
        "items_upgrade_macos_ctrl_click",
        ITEMS_XML,
        with_uniques,
        cx,
    ) else {
        return;
    };
    shell.click("slot-Ring 1");
    let (row, name) = (
        "upgrade-row-The Taming, Prismatic Ring",
        "The Taming, Prismatic Ring",
    );
    // A right click opens the menu of the item, and Escape closes it.
    shell.right_click(row);
    shell.keys("escape");
    assert!(!has_item(&mut shell, name), "a right click adds nothing");
    shell.macos_ctrl_click(row);
    assert!(has_item(&mut shell, name), "Ctrl+click adds the unique");
}

#[gpui::test]
fn mod_f_focuses_the_search_of_the_upgrades(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_upgrade_find", ITEMS_XML, with_uniques, cx) else {
        return;
    };
    shell.click("slot-Ring 1");
    shell.keys("secondary-f");
    shell.keys("a n d");
    assert_eq!(rows(&mut shell, UpgradeSource::All), ["Andvarius"]);
}

fn is_ranking(shell: &mut ItemsShell<'_>) -> bool {
    browser(shell).read_with(shell.cx, |upgrades, _| upgrades.is_ranking())
}

#[gpui::test]
fn the_ranking_runs_only_while_the_upgrades_show(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_upgrade_rank", ITEMS_XML, with_uniques, cx) else {
        return;
    };
    shell.click("slot-Ring 1");
    assert!(is_ranking(&mut shell));

    shell
        .app
        .update(shell.cx, |app, cx| app.select_tab(TabId::Tree, cx));
    shell.cx.run_until_parked();
    assert!(!is_ranking(&mut shell));
    shell.session.update(shell.cx, |session, cx| {
        session.run_edit(|session| session.equip_pool_item(3, "Ring 2"), cx);
    });
    shell.cx.run_until_parked();
    assert!(
        !is_ranking(&mut shell),
        "a build edit does not rank the hidden upgrades"
    );

    shell
        .app
        .update(shell.cx, |app, cx| app.select_tab(TabId::Items, cx));
    shell.cx.run_until_parked();
    assert!(is_ranking(&mut shell));

    shell.click("rail-item-atlas");
    assert!(!is_ranking(&mut shell), "the Atlas tool hides them too");
    shell.click("rail-item-build");
    assert!(is_ranking(&mut shell));

    shell.double_click("slot-Ring 1");
    assert!(!is_ranking(&mut shell), "the editor replaces the upgrades");
}

#[gpui::test]
fn a_new_build_sorts_the_upgrades_by_damage(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_upgrade_sort", ITEMS_XML, with_uniques, cx) else {
        return;
    };
    let sort = |shell: &mut ItemsShell<'_>| {
        browser(shell).read_with(shell.cx, |upgrades, _| upgrades.sort().clone())
    };
    assert_eq!(sort(&mut shell), UpgradeSort::default());
    shell.click("slot-Ring 1");
    shell.click("upgrade-filters");
    shell.pick("upgrade-sort", "name");
    assert_eq!(sort(&mut shell), UpgradeSort::Name);
    assert_eq!(rows(&mut shell, UNIQUES), ["Andvarius", "The Taming"]);
    shell.session.update(shell.cx, |session, cx| {
        session.import_build(ITEMS_XML.to_owned(), ImportTarget::New, None, cx);
    });
    shell.cx.run_until_parked();
    assert_eq!(sort(&mut shell), UpgradeSort::default());
}

/// Scrolls the panel of the upgrades by `y` pixels.
fn scroll_panel(shell: &mut ItemsShell<'_>, y: f32) {
    let panel = shell.bounds("detail-scroll");
    shell.cx.simulate_event(ScrollEvent {
        position: panel.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(y))),
        ..ScrollEvent::default()
    });
    shell.cx.run_until_parked();
}

/// The panel draws only the rows near the part that shows, and a search starts at the first row.
#[gpui::test]
fn a_long_list_draws_the_rows_that_show(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items_with("items_upgrade_rows", ITEMS_XML, with_many_uniques, cx)
    else {
        return;
    };
    shell.cx.simulate_resize(size(px(1600.), px(1000.)));
    shell.click("slot-Ring 1");
    let (first, last) = (
        "upgrade-row-Unique 000, Gold Ring",
        "upgrade-row-Unique 499, Gold Ring",
    );
    assert!(shell.cx.debug_bounds(first).is_some());
    assert!(shell.cx.debug_bounds(last).is_none());

    scroll_panel(&mut shell, -100_000.);
    scroll_panel(&mut shell, -1.);
    assert!(shell.cx.debug_bounds(first).is_none());
    let (row, panel) = (shell.bounds(last), shell.bounds("detail-scroll"));
    assert!(row.bottom() <= panel.bottom(), "{row:?} in {panel:?}");

    shell.keys("secondary-f");
    shell.keys("0 0");
    let row = shell.bounds(first);
    assert!(
        row.top() >= panel.top() && row.bottom() <= panel.bottom(),
        "a new search shows its first item: {row:?} in {panel:?}"
    );
}
