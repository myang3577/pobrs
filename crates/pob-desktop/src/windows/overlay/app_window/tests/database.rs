//! Tests for the items that open in the Database, from the game and from a price check.

use std::sync::Arc;

use gpui::{TestAppContext, VisualTestContext, point};
use pob_core::Game;
use pob_fixtures::workspace_data_dir;

use super::{OverGame, in_game_with, over_game};
use crate::DesktopApp;
use crate::rail::Page;
use crate::windows::overlay::FOCUS_INTERVAL;
use crate::windows::overlay::app_window::view::AppView;
use crate::windows::overlay::tests::price::{
    BELT, RING, TestSite, check_price_in, currency, press, stats,
};
use crate::windows::overlay::tests::{GAME_LEFT, TestOverlay, click, press_on, wait};
use crate::windows::overlay::tray::tests::{TestTray, close};
use crate::windows::test_window::AppWindow;

const LINK: &str = "price-open-entry";

/// An overlay in a game with the shipped game data, and one window of the app behind the game.
fn with_shipped_data(label: &str, cx: &mut TestAppContext) -> Option<(TestOverlay, AppWindow)> {
    in_game_with(label, |_| workspace_data_dir(), cx)
}

/// The card over the game.
fn card(cx: &TestAppContext) -> Option<VisualTestContext> {
    let mut windows = cx.windows().into_iter();
    let card = windows.find(|window| {
        window.downcast::<DesktopApp>().is_none() && window.downcast::<AppView>().is_none()
    })?;
    Some(VisualTestContext::from_window(card, cx))
}

/// The price check over the game.
fn price(cx: &TestAppContext) -> VisualTestContext {
    let mut card = card(cx).unwrap_or_else(|| unreachable!("the price check"));
    assert!(card.debug_bounds("price-header").is_some());
    card
}

/// Opens the price check of `item`.
fn check(game: Game, item: &str, overlay: &TestOverlay, cx: &mut TestAppContext) -> Arc<TestSite> {
    check_price_in(game, TestSite::default(), item, overlay, cx).0
}

/// Presses the key for the Database with the cursor on `item`.
fn open_item(item: &str, overlay: &TestOverlay, cx: &mut TestAppContext) {
    press_on("Ctrl+Alt+D", item, overlay, cx);
}

/// The entry that the app over the game shows.
fn shown_entry(cx: &TestAppContext) -> Option<String> {
    let app = over_game(cx)?;
    assert_eq!(app.page(), Some(Page::Database));
    app.app.read_with(&app.cx, |app, cx| {
        let entry = app.database_page()?.read(cx).selected_id()?;
        Some(entry.key)
    })
}

fn app(cx: &TestAppContext) -> OverGame {
    over_game(cx).unwrap_or_else(|| unreachable!("the app over the game"))
}

/// Opens a rune in `PoE` 2.
fn assert_rune_opens(overlay: &TestOverlay, cx: &mut TestAppContext) {
    overlay.focus(Some(Game::Poe2), cx);
    open_item(&currency("Desert Rune"), overlay, cx);
    let rune = "Metadata/Items/SoulCores/RuneFire";
    assert_eq!(shown_entry(cx).as_deref(), Some(rune));
}

#[gpui::test]
fn the_key_opens_the_item_under_the_cursor(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = with_shipped_data("overlay_entry_key", cx) else {
        return;
    };
    open_item(BELT, &overlay, cx);
    assert_eq!(shown_entry(cx).as_deref(), Some("Headhunter, Leather Belt"));
    app(cx).cx.simulate_keystrokes("shift-space");
    cx.run_until_parked();
    assert!(card(cx).is_none(), "no price check was open");
}

#[gpui::test]
fn an_item_of_the_other_game_opens_after_the_switch(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = with_shipped_data("overlay_entry_game", cx) else {
        return;
    };
    open_item(BELT, &overlay, cx);
    for (game, item, key) in [
        (
            Game::Poe2,
            currency("Desert Rune"),
            "Metadata/Items/SoulCores/RuneFire",
        ),
        (Game::Poe1, BELT.to_owned(), "Headhunter, Leather Belt"),
    ] {
        let mut shown = app(cx);
        shown.cx.simulate_keystrokes("shift-space");
        shown.cx.deactivate_window();
        overlay.focus(Some(game), cx);
        open_item(&item, &overlay, cx);
        assert_eq!(shown_entry(cx).as_deref(), Some(key));
    }
}

#[gpui::test]
fn the_first_item_can_be_of_the_game_without_the_open_build(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = with_shipped_data("overlay_entry_first", cx) else {
        return;
    };
    assert_rune_opens(&overlay, cx);
}

#[gpui::test]
fn an_item_without_an_entry_shows_a_notice(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = with_shipped_data("overlay_entry_none", cx) else {
        return;
    };
    open_item(&currency("Orb of Nothing"), &overlay, cx);
    assert!(over_game(cx).is_none());
    assert!(card(cx).is_some());
}

#[gpui::test]
fn the_app_returns_to_the_price_check_that_opened_it(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = with_shipped_data("overlay_entry_price", cx) else {
        return;
    };
    check(Game::Poe1, BELT, &overlay, cx);
    let opens: [fn(&TestOverlay, &mut TestAppContext); 5] = [
        |overlay, cx| open_item(BELT, overlay, cx),
        |_, cx| click(LINK, &mut price(cx)),
        |_, cx| price(cx).simulate_keystrokes("ctrl-alt-d"),
        |_, cx| price(cx).simulate_keystrokes("shift-space"),
        |overlay, cx| overlay.press("Shift+Space", cx),
    ];
    for (index, open) in opens.into_iter().enumerate() {
        if index == 4 {
            price(cx).deactivate_window();
            wait(FOCUS_INTERVAL, cx);
        }
        open(&overlay, cx);
        cx.run_until_parked();
        assert!(card(cx).is_none(), "way {index}");
        let entry = shown_entry(cx);
        assert_eq!(
            entry.as_deref(),
            Some("Headhunter, Leather Belt"),
            "{index}"
        );
        overlay.input.cursor.set(point(GAME_LEFT + 1200.0, 450.0));
        app(cx).cx.simulate_keystrokes("shift-space");
        cx.run_until_parked();
        wait(FOCUS_INTERVAL, cx);
        wait(FOCUS_INTERVAL, cx);
        assert!(
            price(cx).debug_bounds(LINK).is_some(),
            "way {index}: it stays away from the item"
        );
    }
    price(cx).simulate_keystrokes("escape");
    cx.run_until_parked();
    wait(FOCUS_INTERVAL, cx);
    assert!(card(cx).is_none());
}

#[gpui::test]
fn the_price_check_keeps_its_prices_and_the_edited_filters(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = with_shipped_data("overlay_entry_filters", cx) else {
        return;
    };
    let site = check(Game::Poe1, RING, &overlay, cx);
    let go_and_return = |cx: &mut TestAppContext| {
        price(cx).simulate_keystrokes("ctrl-alt-d");
        app(cx).cx.simulate_keystrokes("shift-space");
        cx.run_until_parked();
    };
    go_and_return(cx);
    assert_eq!(site.searches().len(), 1, "the same search has its listings");
    let mut card = price(cx);
    click("price-min-0", &mut card);
    card.simulate_keystrokes("cmd-a ctrl-a");
    card.simulate_input("50");
    go_and_return(cx);
    let searches = site.searches();
    assert_eq!(searches.len(), 2);
    assert!(stats(&searches[1]).contains("\"min\":50"));
}

#[gpui::test]
fn the_key_opens_the_item_of_a_price_check_away_from_the_cursor(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = with_shipped_data("overlay_entry_away", cx) else {
        return;
    };
    check(Game::Poe1, BELT, &overlay, cx);
    overlay.press("Shift+Space", cx);
    app(cx).cx.simulate_keystrokes("shift-space");
    wait(FOCUS_INTERVAL, cx);
    open_item("", &overlay, cx);
    assert_eq!(shown_entry(cx).as_deref(), Some("Headhunter, Leather Belt"));
}

#[gpui::test]
fn the_price_check_waits_one_look_for_the_keyboard_of_the_game(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = with_shipped_data("overlay_entry_wait", cx) else {
        return;
    };
    for (looks, returns) in [(1, true), (2, false)] {
        check(Game::Poe1, BELT, &overlay, cx);
        overlay.press("Shift+Space", cx);
        overlay.input.game.set(None);
        app(cx).cx.simulate_keystrokes("shift-space");
        cx.run_until_parked();
        assert!(card(cx).is_none());
        for _ in 0..looks {
            wait(FOCUS_INTERVAL, cx);
        }
        overlay.focus(Some(Game::Poe1), cx);
        assert_eq!(card(cx).is_some(), returns, "{looks} looks");
        overlay.event_escape(cx);
    }
}

#[gpui::test]
fn an_item_opens_from_the_tray_with_a_saved_build_of_the_other_game(cx: &mut TestAppContext) {
    let Some((overlay, window)) = with_shipped_data("overlay_entry_tray", cx) else {
        return;
    };
    let _tray = TestTray::start(&overlay.sessions, cx);
    window.session.update(window.cx, |session, cx| {
        session.save_build("PoE 1 build".to_owned(), |_, _| {}, cx);
    });
    window.cx.run_until_parked();
    close(window.cx);
    assert_eq!(cx.windows().len(), 0);
    assert_rune_opens(&overlay, cx);
}

#[gpui::test]
fn a_click_on_the_game_does_not_return_to_the_price_check(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = with_shipped_data("overlay_entry_left", cx) else {
        return;
    };
    check(Game::Poe1, BELT, &overlay, cx);
    click(LINK, &mut price(cx));
    cx.run_until_parked();
    app(cx).cx.deactivate_window();
    for _ in 0..3 {
        wait(FOCUS_INTERVAL, cx);
    }
    assert!(overlay.keys().contains(&"Ctrl+D".to_owned()));
    assert!(card(cx).is_none());
    press(BELT, &overlay, cx);
    price(cx);
}

/// The link of the related item `name` of the group `title`.
fn related(title: &str, name: &str) -> &'static str {
    Box::leak(format!("related-open: {title}: {name}").into_boxed_str())
}

/// Opens the related item `name` of an Orb of Fusing, whose entry has a key with the start `start`.
fn assert_related_opens(label: &str, name: &str, start: &str, cx: &mut TestAppContext) {
    let Some((overlay, _window)) = with_shipped_data(label, cx) else {
        return;
    };
    check(Game::Poe1, &currency("Orb of Fusing"), &overlay, cx);
    let mut card = price(cx);
    assert!(card.debug_bounds(LINK).is_some());
    click(related("Ways to get six links", name), &mut card);
    cx.run_until_parked();
    let entry = shown_entry(cx).unwrap_or_default();
    assert!(entry.starts_with(start), "{entry}");
}

#[gpui::test]
fn a_related_item_opens_its_entry(cx: &mut TestAppContext) {
    let name = "Omen of Connections";
    assert_related_opens("overlay_entry_related", name, "Metadata/Items/", cx);
}

#[gpui::test]
fn a_related_beast_opens_its_monster(cx: &mut TestAppContext) {
    let name = "Craicic Sand Spitter";
    assert_related_opens("overlay_entry_beast", name, "Metadata/Monsters/", cx);
}

#[gpui::test]
fn a_related_item_without_an_entry_is_no_link(cx: &mut TestAppContext) {
    let Some((overlay, _window)) = with_shipped_data("overlay_entry_no_link", cx) else {
        return;
    };
    check(Game::Poe1, &currency("Devouring Fragment"), &overlay, cx);
    let mut card = price(cx);
    let link = |name| related("The Eater of Worlds (Uber)", name);
    assert!(card.debug_bounds(link("Nimis")).is_some());
    assert!(card.debug_bounds(link("Curio of Consumption")).is_none());
}
