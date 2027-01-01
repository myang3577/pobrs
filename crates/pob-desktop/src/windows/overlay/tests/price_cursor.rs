//! Tests for the price check that closes when the cursor leaves the item or the card.

#[cfg(target_os = "macos")]
use gpui::MouseButton;
use gpui::{InputEvent, Modifiers, MouseMoveEvent, TestAppContext, VisualTestContext, point, px};
use pob_session::settings::overlay::OverlayAction;

use super::price::{RING, TestSite, check_price, check_price_on, press};
use super::{GAME_LEFT, TestOverlay, overlay_key, wait};
use crate::windows::overlay::card::CURSOR_INTERVAL;
use crate::windows::overlay::input::HeldModifier;
use crate::windows::overlay::{ActiveOverlay, Overlay};

/// The cursor at the press of the key.
const ITEM: f64 = 300.0;

/// A place in the card, which stands beside the stash.
const CARD: f64 = 700.0;

/// A place on the right side of the card.
const BEHIND_CARD: f64 = 1200.0;

fn is_open(cx: &TestAppContext) -> bool {
    !cx.windows().is_empty()
}

/// Moves the cursor to `x` in the window of the game, and waits until the overlay sees it.
fn move_to(x: f64, overlay: &TestOverlay, cx: &mut TestAppContext) {
    overlay.input.cursor.set(point(GAME_LEFT + x, 450.0));
    wait(CURSOR_INTERVAL, cx);
}

/// Moves the cursor into the card, which gets the move from the system.
fn move_into_card(overlay: &TestOverlay, popup: &mut VisualTestContext) {
    overlay.input.cursor.set(point(GAME_LEFT + CARD, 450.0));
    popup.simulate_mouse_move(point(px(20.), px(20.)), None, Modifiers::default());
}

/// Whether the user holds the modifier that keeps a price open.
fn keeps_price(cx: &TestAppContext) -> bool {
    cx.read(|cx| {
        let active = cx.global::<ActiveOverlay>();
        active.overlay.read(cx).keeps_price()
    })
}

fn has_keyboard(popup: &mut VisualTestContext) -> bool {
    popup.update(|window, _| window.is_window_active())
}

#[gpui::test]
fn the_price_closes_when_the_cursor_leaves_the_item(cx: &mut TestAppContext) {
    let (overlay, _site, _popup) = check_price("price_cursor_leaves", Vec::new(), cx);
    move_to(ITEM + 30.0, &overlay, cx);
    assert!(is_open(cx), "the cursor is still on the item");
    move_to(ITEM + 50.0, &overlay, cx);
    assert!(!is_open(cx));
    assert_eq!(overlay.input.focused_again.get(), 0, "the game kept it");
}

#[gpui::test]
fn ctrl_keeps_the_price_open_on_the_way_to_the_card(cx: &mut TestAppContext) {
    let (overlay, _site, mut popup) = check_price("price_cursor_ctrl", Vec::new(), cx);
    overlay.input.held_modifier.set(Some(HeldModifier::Ctrl));
    move_to(500.0, &overlay, cx);
    assert!(is_open(cx));
    move_into_card(&overlay, &mut popup);
    assert!(has_keyboard(&mut popup));

    overlay.input.held_modifier.set(None);
    wait(CURSOR_INTERVAL, cx);
    assert!(is_open(cx), "the cursor is in the card");
    overlay.input.held_modifier.set(Some(HeldModifier::Ctrl));
    move_to(BEHIND_CARD, &overlay, cx);
    assert!(!is_open(cx), "the cursor left the card");
    overlay.assert_game_has_keyboard(cx);
}

#[gpui::test]
fn the_price_closes_when_the_user_releases_ctrl_on_the_way(cx: &mut TestAppContext) {
    let (overlay, _site, _popup) = check_price("price_cursor_released", Vec::new(), cx);
    overlay.input.held_modifier.set(Some(HeldModifier::Ctrl));
    move_to(500.0, &overlay, cx);
    overlay.input.held_modifier.set(None);
    wait(CURSOR_INTERVAL, cx);
    assert!(!is_open(cx));
}

#[gpui::test]
fn the_card_takes_no_keyboard_without_ctrl(cx: &mut TestAppContext) {
    let (overlay, _site, mut popup) = check_price("price_cursor_no_ctrl", Vec::new(), cx);
    move_into_card(&overlay, &mut popup);
    assert!(!has_keyboard(&mut popup));
    wait(CURSOR_INTERVAL, cx);
    assert!(!is_open(cx));
}

#[gpui::test]
fn a_click_keeps_the_card_open_until_a_click_outside(cx: &mut TestAppContext) {
    let (overlay, _site, mut popup) = check_price("price_cursor_click", Vec::new(), cx);
    overlay.input.held_modifier.set(Some(HeldModifier::Ctrl));
    move_into_card(&overlay, &mut popup);
    popup.simulate_click(point(px(20.), px(20.)), Modifiers::default());
    overlay.input.held_modifier.set(None);
    move_to(BEHIND_CARD, &overlay, cx);
    assert!(is_open(cx));
    overlay.click(BEHIND_CARD, 450.0, cx);
    assert!(!is_open(cx));
}

#[gpui::test]
fn a_cursor_that_left_the_item_before_the_price_gets_no_card(cx: &mut TestAppContext) {
    let (overlay, site, _popup) = check_price("price_cursor_early", Vec::new(), cx);
    overlay.event_escape(cx);
    let searches = site.searches().len();
    overlay.press("Ctrl+D", cx);
    overlay.input.copy(&RING.replace("+70", "+71"));
    move_to(ITEM + 50.0, &overlay, cx);
    assert!(!is_open(cx));
    assert_eq!(site.searches().len(), searches, "it sends no search");
}

#[gpui::test]
fn ctrl_keeps_the_price_open_until_the_price_of_the_next_item(cx: &mut TestAppContext) {
    let (overlay, _site, _popup) = check_price("price_cursor_next", Vec::new(), cx);
    overlay.input.held_modifier.set(Some(HeldModifier::Ctrl));
    move_to(ITEM + 100.0, &overlay, cx);
    press(RING, &overlay, cx);
    overlay.input.held_modifier.set(None);
    wait(CURSOR_INTERVAL, cx);
    assert!(is_open(cx), "the cursor is on the next item");
    move_to(ITEM, &overlay, cx);
    assert!(!is_open(cx));
}

#[gpui::test]
fn the_modifier_is_the_one_of_the_price_check_key(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("price_cursor_modifier", cx);
    for (key, modifier) in [
        ("Ctrl+D", HeldModifier::Ctrl),
        ("Alt+D", HeldModifier::Alt),
        ("Ctrl+Alt+D", HeldModifier::Ctrl),
        ("F6", HeldModifier::Ctrl),
    ] {
        let mut settings = overlay.sessions.overlay();
        let set = settings.set_key(OverlayAction::CheckPrice, overlay_key(key));
        assert!(set.is_ok(), "{key}");
        assert!(overlay.sessions.set_overlay(settings).is_ok());
        for held in [HeldModifier::Ctrl, HeldModifier::Alt] {
            overlay.input.held_modifier.set(Some(held));
            assert_eq!(keeps_price(cx), held == modifier, "{key} {held:?}");
        }
    }
}

#[gpui::test]
fn the_price_stays_open_while_the_cursor_rests(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("price_cursor_rests", cx);
    let _check = check_price_on(TestSite::default(), RING, &overlay, cx);
    for _ in 0..100 {
        wait(CURSOR_INTERVAL, cx);
    }
    assert!(is_open(cx));
}

/// GPUI makes a right click of this click on macOS.
#[cfg(target_os = "macos")]
#[gpui::test]
fn a_click_with_ctrl_uses_the_buttons_of_the_card(cx: &mut TestAppContext) {
    for ctrl_stays in [true, false] {
        let label = format!("price_cursor_ctrl_click_{ctrl_stays}");
        let (overlay, _site, mut popup) = check_price(&label, Vec::new(), cx);
        overlay.input.held_modifier.set(Some(HeldModifier::Ctrl));
        move_into_card(&overlay, &mut popup);
        let close = popup.debug_bounds("price-close");
        let close = close.unwrap_or_else(|| unreachable!("the button")).center();
        popup.simulate_mouse_down(close, MouseButton::Right, Modifiers::default());
        let released = if ctrl_stays {
            MouseButton::Right
        } else {
            overlay.input.held_modifier.set(None);
            MouseButton::Left
        };
        popup.simulate_mouse_up(close, released, Modifiers::default());
        assert!(!is_open(cx), "{ctrl_stays}");
    }
}

#[gpui::test]
fn a_card_that_closes_while_it_takes_the_keyboard_gives_it_back(cx: &mut TestAppContext) {
    let (overlay, _site, mut popup) = check_price("price_cursor_fast", Vec::new(), cx);
    overlay.input.held_modifier.set(Some(HeldModifier::Ctrl));
    overlay.input.cursor.set(point(GAME_LEFT + CARD, 450.0));
    let into_card = MouseMoveEvent {
        position: point(px(20.), px(20.)),
        ..MouseMoveEvent::default()
    };
    popup.update(|window, cx| {
        window.dispatch_event(into_card.to_platform_input(), cx);
    });
    cx.update(|cx| {
        let active = cx.global::<ActiveOverlay>().overlay.clone();
        active.update(cx, Overlay::close_card);
    });
    cx.run_until_parked();
    assert!(!is_open(cx));
    assert_eq!(overlay.input.focused_again.get(), 1);
}
