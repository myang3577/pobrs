//! Tests for the settings page over the game.

use std::sync::Arc;

use gpui::{
    KeyDownEvent, Keystroke, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px,
    size,
};
use pob_core::Game;
use pob_trade::{TradeAnswer, TradeError, TradeRequest, TradeTransport};

use crate::dialogs::trade::site::TradeSite;
use crate::windows::overlay::FOCUS_INTERVAL;
use crate::windows::overlay::tests::{GAME_LEFT, TestOverlay, close_by_the_system, wait};

#[derive(Debug)]
struct NoSite;

impl TradeTransport for NoSite {
    fn send(&self, _: &TradeRequest) -> Result<TradeAnswer, TradeError> {
        Err(TradeError::Request("the tests have no network".to_owned()))
    }
}

/// An overlay in a game.
fn in_game(label: &str, cx: &mut TestAppContext) -> TestOverlay {
    let overlay = TestOverlay::start(label, cx);
    cx.update(|cx| TradeSite::install(Arc::new(NoSite), cx));
    overlay.focus(Some(Game::Poe1), cx);
    overlay
}

/// Opens the page with its key.
fn open(overlay: &TestOverlay, cx: &mut TestAppContext) -> VisualTestContext {
    overlay.press("Shift+Space", cx);
    let window = cx.windows().into_iter().next();
    let window = window.unwrap_or_else(|| unreachable!("the page"));
    VisualTestContext::from_window(window, cx)
}

fn click(selector: &'static str, page: &mut VisualTestContext) {
    let bounds = page.debug_bounds(selector);
    let bounds = bounds.unwrap_or_else(|| unreachable!("{selector} shows"));
    page.simulate_click(bounds.center(), Modifiers::default());
}

#[gpui::test]
fn the_page_covers_the_game_and_takes_the_keyboard(cx: &mut TestAppContext) {
    let overlay = in_game("overlay_window_open", cx);
    let mut page = open(&overlay, cx);
    assert!(page.update(|window, _| window.is_window_active()));
    let place = overlay.input.window_place.get();
    let place = place.map(|place| (place.origin.x, place.size.width));
    assert_eq!(place, Some((GAME_LEFT, 1600.0)));

    // macOS still names the game.
    assert_eq!(overlay.keys(), [""; 0]);
    overlay.press("F5", cx);
    wait(FOCUS_INTERVAL, cx);
    assert_eq!(overlay.sent(), [[]; 0]);
    assert_eq!(cx.windows().len(), 1);
}

#[gpui::test]
fn the_key_escape_the_button_and_the_dimmed_game_close_the_page(cx: &mut TestAppContext) {
    let overlay = in_game("overlay_window_close", cx);
    let closes: [fn(&mut VisualTestContext); 4] = [
        |page| page.simulate_keystrokes("shift-space"),
        |page| page.simulate_keystrokes("escape"),
        |page| click("overlay-page-close", page),
        |page| {
            page.simulate_mouse_down(
                point(px(4.), px(4.)),
                MouseButton::Left,
                Modifiers::default(),
            );
        },
    ];
    for (close, times) in closes.into_iter().zip(1..) {
        let mut page = open(&overlay, cx);
        close(&mut page);
        assert_eq!(cx.windows().len(), 0);
        assert_eq!(overlay.input.focused_again.get(), times);
        wait(FOCUS_INTERVAL, cx);
        assert!(overlay.keys().contains(&"F5".to_owned()));
    }
}

#[gpui::test]
fn a_close_by_the_system_gives_the_keyboard_back_to_the_game(cx: &mut TestAppContext) {
    let overlay = in_game("overlay_window_system_close", cx);
    let mut page = open(&overlay, cx);
    close_by_the_system(&mut page);
    assert_eq!(cx.windows().len(), 0);
    overlay.assert_game_has_keyboard(cx);
}

#[gpui::test]
fn the_keys_of_the_page_work_after_the_user_removes_a_row(cx: &mut TestAppContext) {
    let overlay = in_game("overlay_window_removed_row", cx);
    let mut page = open(&overlay, cx);
    click("overlay-remove-1", &mut page);
    page.run_until_parked();
    assert_eq!(overlay.sessions.overlay().chat_keys().len(), 6);
    assert!(page.update(|window, cx| window.focused(cx).is_some()));
    page.simulate_keystrokes("escape");
    assert_eq!(cx.windows().len(), 0);
}

#[gpui::test]
fn a_text_applies_when_the_page_closes(cx: &mut TestAppContext) {
    let overlay = in_game("overlay_window_text", cx);
    let mut page = open(&overlay, cx);
    click("overlay-text-1", &mut page);
    page.simulate_keystrokes("secondary-a");
    page.simulate_input("hi");
    page.simulate_keystrokes("escape");
    assert_eq!(cx.windows().len(), 0);
    let keys = overlay.sessions.overlay().chat_keys();
    assert_eq!(keys[1].text.as_str(), "hi");
}

#[gpui::test]
fn the_page_has_the_height_of_its_content_when_the_game_is_tall(cx: &mut TestAppContext) {
    let overlay = in_game("overlay_window_tall", cx);
    let mut page = open(&overlay, cx);
    page.simulate_resize(size(px(1600.), px(1600.)));
    let mut heights = ["overlay-page-frame", "overlay-page"].map(|selector| {
        let bounds = page.debug_bounds(selector);
        bounds.map_or(0., |bounds| f32::from(bounds.size.height))
    });
    assert!((700.0..1300.0).contains(&heights[0]), "{heights:?}");
    page.simulate_resize(size(px(1600.), px(600.)));
    heights[0] = page
        .debug_bounds("overlay-page-frame")
        .map_or(0., |bounds| f32::from(bounds.size.height));
    assert!((400.0..500.0).contains(&heights[0]), "{heights:?}");
}

#[gpui::test]
fn a_click_in_the_page_and_the_keys_of_a_recording_do_not_close_it(cx: &mut TestAppContext) {
    let overlay = in_game("overlay_window_stays", cx);
    let mut page = open(&overlay, cx);
    click("overlay-page-frame", &mut page);
    for key in ["escape", "shift-space"] {
        click("overlay-key-wiki", &mut page);
        page.simulate_keystrokes(key);
        assert_eq!(cx.windows().len(), 1, "{key}");
    }
    assert!(
        page.debug_bounds("Shift+Space opens this page in game. Pick another key.")
            .is_some()
    );
    click("overlay-key-wiki", &mut page);
    page.simulate_keystrokes("tab alt-q escape");
    assert_eq!(cx.windows().len(), 0, "Tab ended the recording");
    let wiki = overlay.sessions.overlay();
    assert_eq!(
        wiki,
        pob_session::settings::overlay::OverlaySettings::default()
    );
}

#[gpui::test]
fn the_key_that_the_user_still_holds_does_not_close_the_page(cx: &mut TestAppContext) {
    let overlay = in_game("overlay_window_held", cx);
    let mut page = open(&overlay, cx);
    page.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse("shift-space").unwrap_or_default(),
        is_held: true,
        prefer_character_input: false,
    });
    assert_eq!(cx.windows().len(), 1);
}

#[gpui::test]
fn the_page_opens_without_the_permission_and_asks_for_it(cx: &mut TestAppContext) {
    let overlay = in_game("overlay_window_permission", cx);
    overlay.input.permitted.set(false);
    // The page replaces the card.
    overlay.press("F5", cx);
    let mut page = open(&overlay, cx);
    assert_eq!(cx.windows().len(), 1);
    assert!(page.debug_bounds("overlay-permission").is_some());
    click("overlay-page-permission", &mut page);
    assert_eq!(overlay.input.asked.get(), 1);
    assert_eq!(
        cx.windows().len(),
        0,
        "System Settings is not under the page"
    );
    assert_eq!(overlay.input.focused_again.get(), 0);
}

#[gpui::test]
fn the_page_closes_when_another_app_has_the_keyboard(cx: &mut TestAppContext) {
    let overlay = in_game("overlay_window_left", cx);
    let mut page = open(&overlay, cx);
    page.deactivate_window();
    overlay.focus(None, cx);
    assert_eq!(
        cx.windows().len(),
        1,
        "the keyboard can be between two windows"
    );
    wait(FOCUS_INTERVAL, cx);
    assert_eq!(cx.windows().len(), 0);
    assert_eq!(overlay.input.focused_again.get(), 0);
}
