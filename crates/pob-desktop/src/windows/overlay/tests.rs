//! Tests for the keys of the overlay with a recording input, so no test sends a key.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui::{ClipboardItem, TestAppContext};
use pob_core::Game;
use pob_fixtures::DesktopFixture;
use pob_session::Sessions;
use pob_session::assets::AssetStore;
use pob_session::settings::overlay::{ChatGames, ChatKey, ChatText, KeyModifiers, OverlayKey};

use super::input::{GameInput, Stroke};
use super::{FOCUS_INTERVAL, start_with};

/// The strokes of one press, with the modifiers that the user held.
type Sent = (KeyModifiers, Vec<Stroke>);

/// An input that records what the overlay does.
struct RecordingInput {
    game: Cell<Option<Game>>,
    permitted: Cell<bool>,
    asked: Cell<u32>,
    keys: RefCell<Vec<OverlayKey>>,
    sent: RefCell<Vec<Sent>>,
}

impl GameInput for RecordingInput {
    fn focused_game(&self) -> Option<Game> {
        self.game.get()
    }

    fn register(&self, key: OverlayKey) -> bool {
        self.keys.borrow_mut().push(key);
        true
    }

    fn unregister(&self, key: OverlayKey) {
        self.keys.borrow_mut().retain(|entry| *entry != key);
    }

    fn may_send_keys(&self) -> bool {
        self.permitted.get()
    }

    fn ask_to_send_keys(&self) {
        self.asked.set(self.asked.get() + 1);
    }

    fn send(&self, held: KeyModifiers, strokes: &[Stroke]) {
        self.sent.borrow_mut().push((held, strokes.to_vec()));
    }
}

/// A running overlay with the default settings in a new user folder.
struct TestOverlay {
    _dir: DesktopFixture,
    sessions: Sessions,
    input: Rc<RecordingInput>,
    presses: async_channel::Sender<OverlayKey>,
}

impl TestOverlay {
    fn start(label: &str, cx: &mut TestAppContext) -> Self {
        let dir = DesktopFixture::new(label).unwrap_or_else(|_| unreachable!("the user folder"));
        let sessions = Sessions::new(dir.root(), AssetStore::default());
        let input = Rc::new(RecordingInput {
            game: Cell::new(None),
            permitted: Cell::new(true),
            asked: Cell::default(),
            keys: RefCell::default(),
            sent: RefCell::default(),
        });
        let (sender, presses) = async_channel::unbounded();
        cx.update(|cx| start_with(sessions.clone(), input.clone(), presses, cx));
        let overlay = Self {
            _dir: dir,
            sessions,
            input,
            presses: sender,
        };
        cx.run_until_parked();
        overlay
    }

    /// Gives the keyboard to `game`, and waits until the overlay sees it.
    fn focus(&self, game: Option<Game>, cx: &mut TestAppContext) {
        self.input.game.set(game);
        wait(FOCUS_INTERVAL, cx);
    }

    fn press(&self, key: &str, cx: &mut TestAppContext) {
        assert!(self.presses.try_send(overlay_key(key)).is_ok());
        cx.run_until_parked();
    }

    fn keys(&self) -> Vec<String> {
        let keys = self.input.keys.borrow();
        keys.iter().map(ToString::to_string).collect()
    }

    /// The strokes that the overlay sent since the last call.
    fn sent(&self) -> Vec<Vec<Stroke>> {
        let sent = self.input.sent.take();
        sent.into_iter().map(|(_, strokes)| strokes).collect()
    }
}

fn overlay_key(key: &str) -> OverlayKey {
    key.parse().unwrap_or_else(|_| unreachable!("{key}"))
}

fn wait(time: Duration, cx: &mut TestAppContext) {
    cx.executor().advance_clock(time);
    cx.run_until_parked();
}

fn clipboard(cx: &TestAppContext) -> Option<String> {
    cx.read_from_clipboard().and_then(|item| item.text())
}

const CHAT_COMMAND: [Stroke; 3] = [Stroke::Enter, Stroke::Paste, Stroke::Enter];

#[gpui::test]
fn the_keys_are_global_only_while_their_game_has_the_keyboard(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_focus", cx);
    assert_eq!(overlay.keys(), [""; 0]);
    overlay.focus(Some(Game::Poe1), cx);
    assert_eq!(overlay.keys(), ["F4", "F5", "F7", "F8", "F9", "F10", "F11"]);
    overlay.focus(Some(Game::Poe2), cx);
    assert_eq!(overlay.keys(), ["F5", "F7", "F8", "F9"]);
    overlay.focus(None, cx);
    assert_eq!(overlay.keys(), [""; 0]);
}

#[gpui::test]
fn a_chat_key_sends_one_message_and_restores_the_clipboard(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_chat", cx);
    cx.write_to_clipboard(ClipboardItem::new_string("mine".to_owned()));
    overlay.focus(Some(Game::Poe2), cx);
    overlay.press("F5", cx);
    assert_eq!(overlay.sent(), [CHAT_COMMAND]);
    assert_eq!(clipboard(cx).as_deref(), Some("/hideout"));

    overlay.press("F9", cx);
    assert_eq!(overlay.sent(), [[]; 0], "the first message is not done");
    wait(Duration::from_millis(120), cx);
    assert_eq!(clipboard(cx).as_deref(), Some("mine"));

    overlay.press("F9", cx);
    assert_eq!(overlay.sent(), [CHAT_COMMAND]);
    cx.write_to_clipboard(ClipboardItem::new_string("newer".to_owned()));
    wait(Duration::from_millis(120), cx);
    assert_eq!(clipboard(cx).as_deref(), Some("newer"));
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
    assert_eq!(clipboard(cx), None);
}

#[gpui::test]
fn a_press_without_the_permission_asks_and_sends_nothing(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_permission", cx);
    overlay.input.permitted.set(false);
    overlay.focus(Some(Game::Poe1), cx);
    assert_eq!(overlay.input.asked.get(), 0, "not before a key press");
    overlay.press("F5", cx);
    assert_eq!(overlay.input.asked.get(), 1);
    assert_eq!(overlay.sent(), [[]; 0]);

    overlay.input.permitted.set(true);
    overlay.press("F5", cx);
    assert_eq!(overlay.sent(), [CHAT_COMMAND]);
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
    assert_eq!(overlay.keys(), ["Ctrl+1"]);
    overlay.press("Ctrl+1", cx);
    let held = KeyModifiers {
        ctrl: true,
        ..KeyModifiers::default()
    };
    let strokes = vec![
        Stroke::Enter,
        Stroke::SelectAll,
        Stroke::Paste,
        Stroke::Enter,
    ];
    assert_eq!(overlay.input.sent.take(), [(held, strokes)]);

    settings.set_enabled(false);
    assert!(overlay.sessions.set_overlay(settings).is_ok());
    wait(FOCUS_INTERVAL, cx);
    assert_eq!(overlay.keys(), [""; 0]);
}
