//! The in-game overlay for Path of Exile 1 and 2 on macOS and Windows.
//!
//! The overlay watches which window has the keyboard. While a game has it, the keys of the overlay
//! are global keys of the system, so that they keep their function in all other apps. Each key
//! press does one thing in the game. [`input::GameInput`] has the system calls, so that the tests
//! need no game and no keyboard.

mod card;
mod chat;
mod clipboard;
pub mod input;
mod item;
mod keys;
mod price;
mod stash;
#[cfg(test)]
mod tests;
pub(super) mod tray;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{ActivityGuard, App, AppContext, Context, Entity, Global, Task};
use pob_core::Game;
use pob_session::Sessions;
use pob_session::poe_ninja::prices::PoeNinjaPrices;
use pob_session::settings::overlay::OverlayKey;

use card::{Card, CardContent};
use input::{GameInput, InputEvent, InputEvents, NativeInput, NativeInputError};
use keys::{CLOSE_KEY, GameKey, KeyPress, game_keys};

/// The time between two looks at the window that has the keyboard.
const FOCUS_INTERVAL: Duration = Duration::from_millis(200);

/// The overlay of the process.
struct ActiveOverlay {
    _overlay: Entity<Overlay>,
}

impl Global for ActiveOverlay {}

/// The state of the overlay.
struct Overlay {
    sessions: Sessions,
    ninja: Arc<PoeNinjaPrices>,
    input: Rc<dyn GameInput>,
    /// The game that has the keyboard.
    game: Option<Game>,
    /// The keys of `game`. They are registered, except those that the system refused.
    keys: Vec<GameKey>,
    /// Whether the overlay listens to the mouse.
    watches_mouse: bool,
    /// The work of the last key press. A key press does nothing while it runs.
    work: Option<Task<()>>,
    /// The card over the game.
    card: Option<Card>,
    /// The number of cards that the overlay opened.
    cards_opened: u64,
    /// Keeps macOS from slowing down the timers while a game covers the windows of the app.
    awake: Option<ActivityGuard>,
    _focus: Task<()>,
    _events: Task<()>,
}

/// Starts the overlay with the settings of `sessions` and the prices of `ninja`, and its icon in
/// the menu bar or the tray.
///
/// # Errors
///
/// Returns an error if the system has no global keys for the app.
pub fn start(
    sessions: Sessions,
    ninja: PoeNinjaPrices,
    cx: &mut App,
) -> Result<(), NativeInputError> {
    let (input, events) = NativeInput::new()?;
    start_with(sessions.clone(), ninja, Rc::new(input), events, cx);
    tray::start(sessions, cx);
    Ok(())
}

fn start_with(
    sessions: Sessions,
    ninja: PoeNinjaPrices,
    input: Rc<dyn GameInput>,
    events: InputEvents,
    cx: &mut App,
) {
    let overlay = cx.new(|cx| Overlay::new(sessions, ninja, input, events, cx));
    cx.set_global(ActiveOverlay { _overlay: overlay });
}

impl Overlay {
    fn new(
        sessions: Sessions,
        ninja: PoeNinjaPrices,
        input: Rc<dyn GameInput>,
        events: InputEvents,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.spawn(async move |overlay, cx| {
            while overlay.update(cx, Self::follow_focus).is_ok() {
                cx.background_executor().timer(FOCUS_INTERVAL).await;
            }
        });
        let receiver = cx.spawn(async move |overlay, cx| {
            while let Ok(event) = events.recv().await {
                let done = overlay.update(cx, |overlay, cx| match event {
                    InputEvent::Key(key) => overlay.press(key, cx),
                    InputEvent::Wheel { turn, at } => overlay.turn_wheel(turn, at),
                    InputEvent::Click { at } => overlay.click(at, cx),
                });
                if done.is_err() {
                    break;
                }
            }
        });
        Self {
            sessions,
            ninja: Arc::new(ninja),
            input,
            game: None,
            keys: Vec::new(),
            watches_mouse: false,
            work: None,
            card: None,
            cards_opened: 0,
            awake: None,
            _focus: focus,
            _events: receiver,
        }
    }

    /// Follows the window that has the keyboard, and a change of the settings.
    fn follow_focus(&mut self, cx: &mut Context<Self>) {
        let settings = self.sessions.overlay();
        if !settings.enabled() {
            self.awake = None;
        } else if self.awake.is_none() {
            let guard = cx.background_executor().prevent_app_nap("in-game overlay");
            self.awake = Some(guard);
        }
        self.game = settings.enabled().then(|| self.focused_game()).flatten();
        self.follow_card(self.game.is_some(), cx);
        self.follow_mouse();
        self.follow_keys();
    }

    /// Registers the keys of the game that has the keyboard, and gives back the others.
    fn follow_keys(&mut self) {
        let settings = self.sessions.overlay();
        let mut keys = self.game.map_or_default(|game| game_keys(&settings, game));
        if self.game.is_some() && self.card.as_ref().is_some_and(Card::takes_escape) {
            keys.push(CLOSE_KEY);
        }
        if keys == self.keys {
            return;
        }
        let has = |keys: &[GameKey], key| keys.iter().any(|entry| entry.key == key);
        for old in &self.keys {
            if !has(&keys, old.key) {
                self.input.unregister(old.key);
            }
        }
        for new in &keys {
            if !has(&self.keys, new.key) {
                self.input.register(new.key);
            }
        }
        self.keys = keys;
    }

    /// The game that has the keyboard. macOS also names the game while the card has the keyboard.
    fn focused_game(&self) -> Option<Game> {
        let card_has_keyboard = self.card.as_ref().is_some_and(|card| card.has_keyboard);
        self.input.focused_game().filter(|_| !card_has_keyboard)
    }

    /// Listens to the mouse while a game or the card has the keyboard. The overlay cannot use the
    /// wheel without the permission to send keys, and macOS then asks for one more permission.
    fn follow_mouse(&mut self) {
        let watch = self.game.is_some() || self.card.is_some();
        if watch != self.watches_mouse && (!watch || self.input.may_send_keys()) {
            self.watches_mouse = self.input.watch_mouse(watch);
        }
    }

    /// The game that can get a key now: it has the keyboard, and no work runs. The game can lose
    /// the keyboard between two looks at the focus, so this looks again: the overlay sends nothing
    /// to another window.
    fn ready_game(&self) -> Option<Game> {
        self.game
            .filter(|game| self.work.is_none() && self.focused_game() == Some(*game))
    }

    /// Does the work of `key`.
    fn press(&mut self, key: OverlayKey, cx: &mut Context<Self>) {
        let Some(pressed) = self.keys.iter().find(|entry| entry.key == key) else {
            return;
        };
        let press = pressed.press.clone();
        if press == KeyPress::CloseCard {
            self.close_card(cx);
            return;
        }
        let Some(game) = self.ready_game() else {
            return;
        };
        if !self.input.may_send_keys() {
            self.open_card(CardContent::Permission, cx);
            return;
        }
        match press {
            KeyPress::CheckPrice => self.read_item(game, Self::check_price, cx),
            KeyPress::OpenWiki => self.read_item(game, Self::open_wiki, cx),
            KeyPress::Chat(text) => self.send_chat(text, cx),
            KeyPress::CloseCard => {}
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        for entry in &self.keys {
            self.input.unregister(entry.key);
        }
    }
}
