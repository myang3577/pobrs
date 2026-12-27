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
mod live;
pub(crate) mod page;
mod page_window;
mod price;
mod stash;
#[cfg(test)]
mod tests;
pub(super) mod tray;

use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{ActivityGuard, App, AppContext, Context, Entity, Global, Task, Window};
use pob_core::Game;
use pob_session::Sessions;
use pob_session::poe_ninja::prices::PoeNinjaPrices;
use pob_session::settings::overlay::OverlayKey;
use rustc_hash::FxHashSet;

use card::{Card, CardContent};
use input::{GameInput, InputEvent, InputEvents, NativeInput, NativeInputError};
use keys::{CLOSE_KEY, GameKey, KeyPress, game_keys};
use page_window::PageWindow;

/// The time between two looks at the window that has the keyboard.
const FOCUS_INTERVAL: Duration = Duration::from_millis(200);

/// The overlay of the process.
struct ActiveOverlay {
    overlay: Entity<Overlay>,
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
    /// The keys that the system refused when the overlay tried them last.
    refused_keys: FxHashSet<OverlayKey>,
    /// Whether the overlay listens to the mouse.
    watches_mouse: bool,
    /// The last key that the system reported, and the time.
    last_press: Option<(OverlayKey, Instant)>,
    /// The processes of the games in which the overlay told that it is on.
    announced: FxHashSet<u32>,
    /// The work of the last key press. A key press does nothing while it runs.
    work: Option<Task<()>>,
    /// The card over the game.
    card: Option<Card>,
    /// The number of cards that the overlay opened.
    cards_opened: u64,
    /// The settings page over the game.
    page: Option<PageWindow>,
    /// The number of windows that the overlay opened for the page.
    pages_opened: u64,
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
    cx.set_global(ActiveOverlay { overlay });
}

/// Whether the system lets the app send keys. It is `true` where no overlay runs.
fn may_send_keys(cx: &App) -> bool {
    cx.try_global::<ActiveOverlay>()
        .is_none_or(|active| active.overlay.read(cx).input.may_send_keys())
}

/// Whether the overlay can get `key` from the system.
fn accepts_key(key: OverlayKey, cx: &mut App) -> bool {
    let overlay = cx.try_global::<ActiveOverlay>();
    let overlay = overlay.map(|active| active.overlay.clone());
    overlay.is_none_or(|overlay| overlay.update(cx, |overlay, _| overlay.accepts_key(key)))
}

/// The keys that the system refused when the overlay tried them last.
fn refused_keys(cx: &App) -> FxHashSet<OverlayKey> {
    cx.try_global::<ActiveOverlay>()
        .map_or_default(|active| active.overlay.read(cx).refused_keys.clone())
}

/// Makes the system ask the user to let the app send keys, after the current event.
fn ask_for_permission(cx: &mut App) {
    cx.defer(|cx| {
        if let Some(active) = cx.try_global::<ActiveOverlay>() {
            let overlay = active.overlay.clone();
            overlay.update(cx, Overlay::ask_for_permission);
        }
    });
}

/// Calls `close` when the system closes the window of a view, for example after `Alt+F4`. The
/// overlay then removes the window itself, so that it gives the keyboard back to the game.
fn on_system_close<V: 'static>(
    window: &Window,
    close: fn(&mut V, &mut Context<V>),
    cx: &Context<V>,
) {
    let view = cx.weak_entity();
    window.on_window_should_close(cx, move |_, cx| {
        // The system still uses the window during this call.
        let view = view.clone();
        cx.spawn(async move |cx| view.update(cx, close)).detach();
        false
    });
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
            refused_keys: FxHashSet::default(),
            watches_mouse: false,
            last_press: None,
            announced: FxHashSet::default(),
            work: None,
            card: None,
            cards_opened: 0,
            page: None,
            pages_opened: 0,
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
        if !settings.enabled() {
            self.announced.clear();
            self.close_card(cx);
        }
        self.follow_card(self.game.is_some(), cx);
        self.follow_page(self.game.is_some(), cx);
        self.follow_mouse();
        self.follow_keys();
        self.announce(&settings, cx);
    }

    /// Registers the keys of the game that has the keyboard, and gives back the others.
    fn follow_keys(&mut self) {
        let settings = self.sessions.overlay();
        let mut keys = self.game.map_or_default(|game| game_keys(&settings, game));
        if self.game.is_some()
            && (self.card.as_ref().is_some_and(Card::takes_escape) || self.page.is_some())
        {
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
                self.register(new.key);
            }
        }
        self.keys = keys;
    }

    /// Asks the system for `key`. Returns whether the overlay has it now.
    fn register(&mut self, key: OverlayKey) -> bool {
        let accepted = self.input.register(key);
        if accepted {
            self.refused_keys.remove(&key);
        } else {
            self.refused_keys.insert(key);
        }
        accepted
    }

    /// The game that has the keyboard. macOS also names the game while a window of the overlay has
    /// the keyboard.
    fn focused_game(&self) -> Option<Game> {
        let own_window = self.card.as_ref().is_some_and(|card| card.has_keyboard)
            || self.page.as_ref().is_some_and(|page| page.has_keyboard);
        self.input.focused_game().filter(|_| !own_window)
    }

    /// Listens to the mouse while a game or the card has the keyboard. The overlay cannot use the
    /// wheel without the permission to send keys, and macOS then asks for one more permission.
    fn follow_mouse(&mut self) {
        let watch = self.game.is_some() || self.card.is_some();
        if watch != self.watches_mouse && (!watch || self.input.may_send_keys()) {
            self.watches_mouse = self.input.watch_mouse(watch);
        }
    }

    /// Whether the system gives `key` to the overlay. The overlay keeps only the keys of the game
    /// that has the keyboard.
    fn accepts_key(&mut self, key: OverlayKey) -> bool {
        let is_own = self.keys.iter().any(|entry| entry.key == key);
        if is_own && !self.refused_keys.contains(&key) {
            return true;
        }
        let accepted = self.register(key);
        if accepted && !is_own {
            self.input.unregister(key);
        }
        accepted
    }

    /// The game that can get a key now: it has the keyboard, and no work runs. The game can lose
    /// the keyboard between two looks at the focus, so this looks again: the overlay sends nothing
    /// to another window.
    fn ready_game(&self) -> Option<Game> {
        self.game
            .filter(|game| self.work.is_none() && self.focused_game() == Some(*game))
    }

    /// Whether a press of `key` comes from a key that the user still holds. The system reports such
    /// a press as a new one after the overlay released the key.
    fn is_held(&mut self, key: OverlayKey, cx: &Context<Self>) -> bool {
        let now = cx.background_executor().now();
        let last = self.last_press.replace((key, now));
        last.is_some_and(|(last, at)| {
            last == key && now.duration_since(at) < self.input.repeat_time()
        })
    }

    /// Does the work of `key`.
    fn press(&mut self, key: OverlayKey, cx: &mut Context<Self>) {
        let Some(pressed) = self.keys.iter().find(|entry| entry.key == key) else {
            return;
        };
        let press = pressed.press.clone();
        if self.game.is_some() && self.focused_game() == self.game {
            self.input.release(key);
        }
        if self.is_held(key, cx) {
            return;
        }
        match press {
            KeyPress::Close => {
                self.close_card(cx);
                self.close_page(cx);
                return;
            }
            KeyPress::OpenSettings if self.page.is_some() => {
                self.close_page(cx);
                return;
            }
            _ => {}
        }
        let Some(game) = self.ready_game() else {
            return;
        };
        // The page tells how to give the permission, so it opens without it.
        if press == KeyPress::OpenSettings {
            self.open_page(cx);
            return;
        }
        if !self.input.may_send_keys() {
            self.open_card(CardContent::Permission, cx);
            return;
        }
        match press {
            KeyPress::CheckPrice => self.read_item(game, Self::check_price, cx),
            KeyPress::OpenWiki => self.read_item(game, Self::open_wiki, cx),
            KeyPress::Chat(text) => self.send_chat(text, cx),
            KeyPress::OpenSettings | KeyPress::Close => {}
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
