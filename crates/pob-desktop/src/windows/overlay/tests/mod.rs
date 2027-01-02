//! Tests for the keys of the overlay with a recording input, so no test sends a key.

mod card;
pub(in crate::windows::overlay) mod held;
mod listing_preview;
mod live;
pub(in crate::windows::overlay) mod price;
mod price_cursor;
mod price_filters;
mod price_view;
mod recording_input;
mod related;
mod unidentified;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{Modifiers, TestAppContext, VisualTestContext, point};
use pob_core::Game;
use pob_fixtures::DesktopFixture;
use pob_session::Sessions;
use pob_session::assets::AssetStore;
use pob_session::import::TransferError;
use pob_session::poe_ninja::prices::{NinjaAnswer, PoeNinjaPrices, PoeNinjaSource};
use pob_session::settings::overlay::{ChatGames, ChatKey, ChatText, OverlayKey};
use pob_trade::SystemClock;

use self::recording_input::RecordingInput;
use super::chat::PASTE_TIME;
use super::clipboard::RESTORE_INTERVAL;
use super::input::{InputEvent, Stroke, WheelTurn};
use super::item::{COPY_INTERVAL, COPY_LOOKS};
use super::{FOCUS_INTERVAL, start_with};

/// The left edge of the window of the game, which is on the second screen.
pub(in crate::windows::overlay) const GAME_LEFT: f64 = 2000.0;

/// The price of one belt on poe.ninja.
const NINJA_BELTS: &str = r#"{"lines": [{"name": "Headhunter", "baseType": "Leather Belt",
    "sparkLine": {"totalChange": -13.26, "data": [0, -13.26]}, "chaosValue": 12500,
    "divineValue": 62, "detailsId": "headhunter-leather-belt"}]}"#;

/// poe.ninja with one league and the price of one belt.
struct TestNinja;

impl PoeNinjaSource for TestNinja {
    fn get(&self, url: &str, _: Option<&str>) -> Result<NinjaAnswer, TransferError> {
        let body = if url.ends_with("leagues") {
            r#"[{"id": "Covens", "name": "Covens"}]"#
        } else {
            NINJA_BELTS
        };
        Ok(NinjaAnswer {
            status: 200,
            etag: None,
            body: body.to_owned(),
        })
    }
}

/// Turns the overlay of `sessions` on, as the user does.
pub(in crate::windows::overlay) fn turn_on(sessions: &Sessions) {
    let mut settings = sessions.overlay();
    settings.set_enabled(true);
    assert!(sessions.set_overlay(settings).is_ok());
}

/// A running overlay with the default keys in a new user folder.
pub(in crate::windows::overlay) struct TestOverlay {
    pub(in crate::windows::overlay) dir: DesktopFixture,
    pub(in crate::windows::overlay) sessions: Sessions,
    pub(in crate::windows::overlay) input: Rc<RecordingInput>,
    events: async_channel::Sender<InputEvent>,
}

impl TestOverlay {
    pub(in crate::windows::overlay) fn start(label: &str, cx: &mut TestAppContext) -> Self {
        assert!(cx.update(rubigo::init).is_ok());
        let dir = DesktopFixture::new(label).unwrap_or_else(|_| unreachable!("the user folder"));
        let sessions = Sessions::new(dir.root(), AssetStore::default());
        Self::start_on(dir, sessions, cx)
    }

    /// Starts the overlay in an app that has `sessions` in the user folder `dir`.
    pub(in crate::windows::overlay) fn start_on(
        dir: DesktopFixture,
        sessions: Sessions,
        cx: &mut TestAppContext,
    ) -> Self {
        turn_on(&sessions);
        let input = Rc::new(RecordingInput::new());
        let (sender, events) = async_channel::unbounded();
        let ninja = PoeNinjaPrices::new(Arc::new(TestNinja), Arc::new(SystemClock), dir.root());
        let ninja = Arc::new(ninja);
        cx.update(|cx| start_with(sessions.clone(), ninja, input.clone(), events, cx));
        let overlay = Self {
            dir,
            sessions,
            input,
            events: sender,
        };
        cx.run_until_parked();
        overlay
    }

    /// Gives the keyboard to `game`, and waits until the overlay sees it.
    pub(in crate::windows::overlay) fn focus(&self, game: Option<Game>, cx: &mut TestAppContext) {
        self.input.game.set(game);
        wait(FOCUS_INTERVAL, cx);
    }

    pub(in crate::windows::overlay) fn press(&self, key: &str, cx: &mut TestAppContext) {
        self.event(InputEvent::Key(overlay_key(key)), cx);
    }

    pub(in crate::windows::overlay) fn event_escape(&self, cx: &mut TestAppContext) {
        self.event(InputEvent::Key(OverlayKey::ESC), cx);
    }

    /// Turns the wheel with the cursor at `x` and `y` in the window of the game.
    fn wheel(&self, turn: WheelTurn, x: f64, y: f64, cx: &mut TestAppContext) {
        let at = point(GAME_LEFT + x, y);
        self.event(InputEvent::Wheel { turn, at }, cx);
    }

    /// Clicks at `x` and `y` in the window of the game.
    fn click(&self, x: f64, y: f64, cx: &mut TestAppContext) {
        assert!(
            self.input.watches_clicks.get(),
            "the system reports no click"
        );
        let at = point(GAME_LEFT + x, y);
        self.event(InputEvent::Click { at }, cx);
    }

    fn event(&self, event: InputEvent, cx: &mut TestAppContext) {
        assert!(self.events.try_send(event).is_ok());
        cx.run_until_parked();
    }

    pub(in crate::windows::overlay) fn keys(&self) -> Vec<String> {
        let keys = self.input.keys.borrow();
        keys.iter().map(ToString::to_string).collect()
    }

    /// Fails unless the overlay gave the keyboard back to the game once, and has its keys again.
    pub(in crate::windows::overlay) fn assert_game_has_keyboard(&self, cx: &mut TestAppContext) {
        assert_eq!(self.input.focused_again.get(), 1);
        wait(FOCUS_INTERVAL, cx);
        assert!(self.keys().contains(&"F5".to_owned()));
    }

    /// The strokes that the overlay sent since the last call.
    pub(in crate::windows::overlay) fn sent(&self) -> Vec<Vec<Stroke>> {
        let sent = self.input.sent.take();
        sent.into_iter().map(|(_, strokes)| strokes).collect()
    }
}

/// Clicks the middle of the element `selector`.
pub(in crate::windows::overlay) fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(selector);
    let bounds = bounds.unwrap_or_else(|| unreachable!("{selector} shows"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

/// Closes the window of `cx` as `Alt+F4` does.
pub(in crate::windows::overlay) fn close_by_the_system(cx: &mut VisualTestContext) {
    if cx.simulate_close() {
        cx.update(|window, _| window.remove_window());
    }
    cx.run_until_parked();
}

pub(in crate::windows::overlay) fn overlay_key(key: &str) -> OverlayKey {
    key.parse().unwrap_or_else(|_| unreachable!("{key}"))
}

/// Presses `key` with the cursor on `item`, which the game copies.
pub(in crate::windows::overlay) fn press_on(
    key: &str,
    item: &str,
    overlay: &TestOverlay,
    cx: &mut TestAppContext,
) {
    overlay.press(key, cx);
    overlay.input.copy(item);
    wait_for_the_copy(cx);
    cx.run_until_parked();
}

pub(in crate::windows::overlay) fn wait(time: Duration, cx: &mut TestAppContext) {
    cx.executor().advance_clock(time);
    cx.run_until_parked();
}

const CHAT_COMMAND: [Stroke; 3] = [Stroke::Enter, Stroke::Paste, Stroke::Enter];

#[gpui::test]
fn the_keys_are_global_only_while_their_game_has_the_keyboard(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_focus", cx);
    assert_eq!(overlay.keys(), [""; 0]);
    overlay.focus(Some(Game::Poe1), cx);
    assert_eq!(
        overlay.keys(),
        [
            "Shift+Space",
            "Ctrl+D",
            "Ctrl+Alt+D",
            "Ctrl+Alt+W",
            "F4",
            "F5",
            "F7",
            "F8",
            "F9",
            "F10",
            "F11"
        ]
    );
    overlay.focus(Some(Game::Poe2), cx);
    assert_eq!(
        overlay.keys(),
        [
            "Shift+Space",
            "Ctrl+D",
            "Ctrl+Alt+D",
            "Ctrl+Alt+W",
            "F5",
            "F7",
            "F8",
            "F9"
        ]
    );
    overlay.focus(None, cx);
    assert_eq!(overlay.keys(), [""; 0]);
}

#[gpui::test]
fn a_chat_key_sends_one_message_and_restores_the_clipboard(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_chat", cx);
    let input = &overlay.input;
    input.copy("mine");
    overlay.focus(Some(Game::Poe2), cx);
    overlay.press("F5", cx);
    let sent = input.sent.take();
    assert_eq!(sent, [("/hideout".to_owned(), CHAT_COMMAND.to_vec())]);

    overlay.press("F9", cx);
    assert_eq!(overlay.sent(), [[]; 0], "the first message is not done");
    wait(PASTE_TIME, cx);
    assert_eq!(input.clipboard_text().as_deref(), Some("mine"));

    overlay.press("F9", cx);
    assert_eq!(overlay.sent(), [CHAT_COMMAND]);
    input.copy("newer");
    wait(PASTE_TIME, cx);
    assert_eq!(input.clipboard_text().as_deref(), Some("newer"));
}

#[gpui::test]
fn a_clipboard_that_refuses_the_text_sends_nothing(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_clipboard_refused", cx);
    let input = &overlay.input;
    input.copy("password");
    overlay.focus(Some(Game::Poe1), cx);
    for refused in [&input.refused_writes, &input.refused_reads] {
        refused.set(1);
        overlay.press("F5", cx);
        assert_eq!(overlay.sent(), [[]; 0]);
        assert_eq!(input.clipboard_text().as_deref(), Some("password"));
    }
    overlay.press("F5", cx);
    assert_eq!(overlay.sent(), [CHAT_COMMAND]);
}

#[gpui::test]
fn the_overlay_tries_again_to_restore_the_clipboard(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_clipboard_retry", cx);
    let input = &overlay.input;
    input.copy("mine");
    overlay.focus(Some(Game::Poe1), cx);
    overlay.press("F5", cx);
    input.refused_writes.set(2);
    wait(PASTE_TIME, cx);
    assert_eq!(input.clipboard_text().as_deref(), Some("/hideout"));
    wait(RESTORE_INTERVAL, cx);
    wait(RESTORE_INTERVAL, cx);
    assert_eq!(input.clipboard_text().as_deref(), Some("mine"));
}

#[gpui::test]
fn a_press_after_the_game_lost_the_keyboard_sends_nothing(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_lost_focus", cx);
    overlay.focus(Some(Game::Poe1), cx);
    for other in [None, Some(Game::Poe2)] {
        overlay.input.game.set(other);
        overlay.press("F5", cx);
    }
    overlay.input.game.set(Some(Game::Poe1));
    overlay.press("F6", cx);
    assert_eq!(overlay.sent(), [[]; 0]);
    assert_eq!(overlay.input.clipboard_text(), None);
}

#[gpui::test]
fn a_change_of_the_settings_applies_at_once(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_settings_change", cx);
    overlay.focus(Some(Game::Poe1), cx);
    let mut settings = overlay.sessions.overlay();
    let thanks = ChatText::new("thanks").map(|text| ChatKey {
        key: overlay_key("Ctrl+1"),
        text,
        games: ChatGames::Both,
    });
    assert!(settings.set_chat_keys(thanks.into_iter().collect()).is_ok());
    assert!(overlay.sessions.set_overlay(settings.clone()).is_ok());
    wait(FOCUS_INTERVAL, cx);
    assert_eq!(
        overlay.keys(),
        [
            "Shift+Space",
            "Ctrl+D",
            "Ctrl+Alt+D",
            "Ctrl+Alt+W",
            "Ctrl+1"
        ]
    );
    overlay.press("Ctrl+1", cx);
    let strokes = vec![
        Stroke::Enter,
        Stroke::SelectAll,
        Stroke::Paste,
        Stroke::Enter,
    ];
    assert_eq!(overlay.sent(), [strokes]);

    settings.set_enabled(false);
    assert!(overlay.sessions.set_overlay(settings).is_ok());
    wait(FOCUS_INTERVAL, cx);
    assert_eq!(overlay.keys(), [""; 0]);
}

const RING: &str = "Item Class: Rings\r\nRarity: Rare\r\nGale Loop\r\nRuby Ring\r\n--------\r\n";

fn wait_for_the_copy(cx: &mut TestAppContext) {
    for _ in 0..COPY_LOOKS {
        wait(COPY_INTERVAL, cx);
    }
}

#[gpui::test]
fn the_wiki_key_opens_the_page_of_the_item_and_restores_the_clipboard(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_wiki", cx);
    let input = &overlay.input;
    for (game, url) in [
        (Game::Poe1, "https://www.poewiki.net/wiki/Ruby_Ring"),
        (Game::Poe2, "https://www.poe2wiki.net/wiki/Ruby_Ring"),
    ] {
        input.copy("mine");
        overlay.focus(Some(game), cx);
        overlay.press("Ctrl+Alt+W", cx);
        let sent = input.sent.take();
        assert_eq!(sent, [(String::new(), vec![Stroke::CopyItem])]);

        wait(COPY_INTERVAL, cx);
        overlay.press("F5", cx);
        assert_eq!(
            overlay.sent(),
            [[]; 0],
            "the overlay still waits for the item"
        );
        input.copy(RING);
        wait(COPY_INTERVAL, cx);
        assert_eq!(cx.opened_url().as_deref(), Some(url));
        assert_eq!(input.clipboard_text().as_deref(), Some("mine"));
    }
}

#[gpui::test]
fn the_wiki_key_does_not_use_an_item_from_before(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_no_item", cx);
    overlay.input.copy(RING);
    overlay.focus(Some(Game::Poe1), cx);
    overlay.input.refused_writes.set(1);
    overlay.press("Ctrl+Alt+W", cx);
    assert_eq!(
        overlay.sent(),
        [[]; 0],
        "the old item is still on the clipboard"
    );

    overlay.press("Ctrl+Alt+W", cx);
    wait_for_the_copy(cx);
    assert_eq!(cx.opened_url(), None);
    assert_eq!(overlay.input.clipboard_text().as_deref(), Some(RING));
    overlay.press("F5", cx);
    assert_eq!(overlay.sent().len(), 2, "the overlay is ready again");
}

#[gpui::test]
fn a_text_that_the_user_copies_during_the_read_stays(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_copy_during_read", cx);
    overlay.input.copy("mine");
    overlay.focus(Some(Game::Poe1), cx);
    overlay.press("Ctrl+Alt+W", cx);
    overlay.input.copy("newer");
    wait_for_the_copy(cx);
    assert_eq!(overlay.input.clipboard_text().as_deref(), Some("newer"));
    assert_eq!(cx.opened_url(), None);
}

#[gpui::test]
fn a_wheel_step_outside_the_stash_changes_the_tab_once(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_wheel", cx);
    overlay.focus(Some(Game::Poe1), cx);
    overlay.wheel(WheelTurn::Down, 900.0, 400.0, cx);
    assert_eq!(overlay.sent(), [[Stroke::NextTab]]);
    overlay.wheel(WheelTurn::Up, 900.0, 400.0, cx);
    assert_eq!(overlay.sent(), [[Stroke::PreviousTab]]);
    // The tabs are above the items of the stash.
    overlay.wheel(WheelTurn::Up, 200.0, 40.0, cx);
    assert_eq!(overlay.sent(), [[Stroke::PreviousTab]]);
}

#[gpui::test]
fn a_wheel_step_sends_nothing_on_the_stash_or_outside_the_game(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_wheel_ignored", cx);
    overlay.focus(Some(Game::Poe2), cx);
    overlay.wheel(WheelTurn::Down, 200.0, 400.0, cx);
    overlay.wheel(WheelTurn::Down, -50.0, 40.0, cx);
    overlay.input.game.set(None);
    overlay.wheel(WheelTurn::Down, 900.0, 400.0, cx);
    overlay.input.game.set(Some(Game::Poe2));
    overlay.press("F5", cx);
    overlay.wheel(WheelTurn::Down, 900.0, 400.0, cx);
    assert_eq!(
        overlay.sent(),
        [CHAT_COMMAND],
        "no step during the work of a key"
    );
}

#[gpui::test]
fn the_overlay_listens_to_the_wheel_only_in_the_game_and_with_the_permission(
    cx: &mut TestAppContext,
) {
    let overlay = TestOverlay::start("overlay_wheel_watch", cx);
    let input = &overlay.input;
    input.permitted.set(false);
    overlay.focus(Some(Game::Poe1), cx);
    assert!(!input.watches_mouse.get());
    input.permitted.set(true);
    wait(FOCUS_INTERVAL, cx);
    assert!(input.watches_mouse.get());
    overlay.focus(None, cx);
    assert!(!input.watches_mouse.get());
}
