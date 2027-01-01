//! The system calls of the overlay on macOS and Windows.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_channel::Sender;
use enigo::{Direction, Enigo, InputResult, Key, Keyboard, Settings};
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use gpui::{AnyWindowHandle, App, AsyncApp, Bounds, ClipboardItem, Point};
use pob_core::Game;
use pob_session::settings::overlay::OverlayKey;
#[cfg(target_os = "windows")]
use winsafe::prelude::Handle;

use super::key_code::key_code;
use super::mouse::{ClickWatch, MouseWatch};
use super::screen::{self, Screen};
use super::{GameInput, HeldModifier, InputEvent, InputEvents, KeyRepeat, Stroke};

/// The bundle ID of each game.
#[cfg(target_os = "macos")]
const GAMES: [(&str, Game); 2] = [
    ("com.GGG.PathOfExile", Game::Poe1),
    ("com.GGG.PathOfExile2", Game::Poe2),
];

/// The window title of each game.
#[cfg(target_os = "windows")]
const GAMES: [(&str, Game); 2] = [
    ("Path of Exile", Game::Poe1),
    ("Path of Exile 2", Game::Poe2),
];

/// The window classes of File Explorer. The window of the install folder of a game can have the
/// same title as the game.
#[cfg(target_os = "windows")]
const EXPLORER_CLASSES: [&str; 2] = ["CabinetWClass", "ExploreWClass"];

/// The modifier of a paste.
#[cfg(target_os = "macos")]
const PASTE_MODIFIER: Key = Key::Meta;
#[cfg(target_os = "windows")]
const PASTE_MODIFIER: Key = Key::Control;

/// The keys `A`, `C`, and `V` by their place on the keyboard. A search by character reads the
/// keyboard layout, which macOS permits only on the main thread and which some layouts do not have.
#[cfg(target_os = "macos")]
const KEY_A: Key = Key::Other(0);
#[cfg(target_os = "macos")]
const KEY_C: Key = Key::Other(8);
#[cfg(target_os = "macos")]
const KEY_V: Key = Key::Other(9);
#[cfg(target_os = "windows")]
const KEY_A: Key = Key::A;
#[cfg(target_os = "windows")]
const KEY_C: Key = Key::C;
#[cfg(target_os = "windows")]
const KEY_V: Key = Key::V;

/// The slowest repeat in the settings of Windows, for a system that gives no value.
const SLOWEST_REPEAT: KeyRepeat = KeyRepeat {
    delay: Duration::from_secs(1),
    interval: Duration::from_millis(500),
};

/// Why the overlay has no global keys.
#[derive(Debug, thiserror::Error)]
#[error("the system has no global keys for the overlay: {0}")]
pub struct NativeInputError(#[from] global_hotkey::Error);

/// The keys that the system knows by a number.
type KeyNumbers = Arc<Mutex<HashMap<u32, OverlayKey>>>;

/// The system calls of the overlay on macOS and Windows.
pub struct NativeInput {
    manager: GlobalHotKeyManager,
    registered: KeyNumbers,
    /// The sender of the keys, from the first time that the system lets the app send keys.
    sender: RefCell<Option<Enigo>>,
    /// Where the presses and the turns of the wheel go.
    events: Sender<InputEvent>,
    mouse: RefCell<Option<MouseWatch>>,
    clicks: ClickWatch,
    /// The window of the game that had the keyboard last.
    #[cfg(target_os = "windows")]
    game_window: RefCell<Option<winsafe::HWND>>,
}

impl NativeInput {
    /// Connects to the global keys of the system. Call it on the main thread, once in a process.
    ///
    /// # Errors
    ///
    /// Returns an error if the system refuses the connection.
    pub fn new() -> Result<(Self, InputEvents), NativeInputError> {
        let manager = GlobalHotKeyManager::new()?;
        let registered = KeyNumbers::default();
        let (events, received) = async_channel::unbounded();
        let sender = events.clone();
        let known = registered.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state != HotKeyState::Pressed {
                return;
            }
            let known = known.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(key) = known.get(&event.id) {
                let _ = sender.try_send(InputEvent::Key(*key));
            }
        }));
        let input = Self {
            manager,
            registered,
            sender: RefCell::default(),
            events,
            mouse: RefCell::default(),
            clicks: ClickWatch::default(),
            #[cfg(target_os = "windows")]
            game_window: RefCell::default(),
        };
        Ok((input, received))
    }
}

impl NativeInput {
    /// Calls `send` with the connection for keys, if the system lets the app send keys.
    fn with_sender(&self, send: impl FnOnce(&mut Enigo)) {
        let mut sender = self.sender.borrow_mut();
        if sender.is_none() {
            *sender = connect(false);
        }
        if let Some(sender) = sender.as_mut() {
            send(sender);
        }
    }
}

/// The key of the system for `key`. Its text has the names that the library reads.
fn hot_key(key: OverlayKey) -> Option<HotKey> {
    key.to_string().parse().ok()
}

/// A connection for the keys that the overlay sends. `None` when the system does not let the app
/// send keys. With `ask`, macOS then asks the user.
fn connect(ask: bool) -> Option<Enigo> {
    Enigo::new(&Settings {
        open_prompt_to_get_permissions: ask,
        ..Settings::default()
    })
    .ok()
}

impl GameInput for NativeInput {
    #[cfg(target_os = "macos")]
    fn focused_game(&self) -> Option<Game> {
        let app = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication()?;
        game_of(&app.bundleIdentifier()?.to_string())
    }

    #[cfg(target_os = "windows")]
    fn focused_game(&self) -> Option<Game> {
        let window = winsafe::HWND::GetForegroundWindow()?;
        let game = game_of(&window.GetWindowText().ok()?)?;
        let class = window.GetClassName().ok()?;
        if EXPLORER_CLASSES.contains(&class.as_str()) {
            return None;
        }
        self.game_window.replace(Some(window));
        Some(game)
    }

    #[cfg(target_os = "macos")]
    fn focused_process(&self) -> Option<u32> {
        let app = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication()?;
        app.processIdentifier().try_into().ok()
    }

    #[cfg(target_os = "windows")]
    fn focused_process(&self) -> Option<u32> {
        let (_, process) = winsafe::HWND::GetForegroundWindow()?.GetWindowThreadProcessId();
        Some(process)
    }

    fn register(&self, key: OverlayKey) -> bool {
        let Some(hot_key) = hot_key(key) else {
            return false;
        };
        let accepted = self.manager.register(hot_key).is_ok();
        if accepted {
            self.registered
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(hot_key.id(), key);
        }
        accepted
    }

    fn unregister(&self, key: OverlayKey) {
        let Some(hot_key) = hot_key(key) else {
            return;
        };
        let known = self
            .registered
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&hot_key.id());
        if known.is_some() {
            let _ = self.manager.unregister(hot_key);
        }
    }

    fn release(&self, key: OverlayKey) {
        if let Some(code) = key_code(key) {
            self.with_sender(|sender| {
                let _ = sender.key(Key::Other(code), Direction::Release);
            });
        }
    }

    #[cfg(target_os = "macos")]
    fn key_repeat(&self) -> KeyRepeat {
        use objc2_app_kit::NSEvent;
        // The delay is very long when the user turned the repeat off.
        let time = |seconds: f64| Duration::try_from_secs_f64(seconds.min(60.0));
        KeyRepeat {
            delay: time(NSEvent::keyRepeatDelay()).unwrap_or(SLOWEST_REPEAT.delay),
            interval: time(NSEvent::keyRepeatInterval()).unwrap_or(SLOWEST_REPEAT.interval),
        }
    }

    #[cfg(target_os = "windows")]
    fn key_repeat(&self) -> KeyRepeat {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;
        // The setting is 0 to 3, in steps of a quarter of a second.
        let steps = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Control Panel\Keyboard")
            .and_then(|keyboard| keyboard.get_value::<String, _>("KeyboardDelay"))
            .ok()
            .and_then(|steps| steps.parse::<u32>().ok())
            .filter(|steps| *steps <= 3);
        KeyRepeat {
            delay: steps.map_or(SLOWEST_REPEAT.delay, |steps| {
                Duration::from_millis(250) * (steps + 1)
            }),
            ..SLOWEST_REPEAT
        }
    }

    #[cfg(target_os = "macos")]
    fn is_held(&self, modifier: HeldModifier) -> bool {
        use objc2_core_graphics::{CGEventFlags, CGEventSource, CGEventSourceStateID};
        let flag = match modifier {
            HeldModifier::Ctrl => CGEventFlags::MaskControl,
            HeldModifier::Alt => CGEventFlags::MaskAlternate,
        };
        // The state of the keyboard itself does not have the keys that the overlay sends.
        CGEventSource::flags_state(CGEventSourceStateID::HIDSystemState).contains(flag)
    }

    /// The overlay releases no `Ctrl` and no `Alt` that the user holds for a copy of an item.
    #[cfg(target_os = "windows")]
    fn is_held(&self, modifier: HeldModifier) -> bool {
        winsafe::GetAsyncKeyState(match modifier {
            HeldModifier::Ctrl => winsafe::co::VK::CONTROL,
            HeldModifier::Alt => winsafe::co::VK::MENU,
        })
    }

    fn may_send_keys(&self) -> bool {
        connect(false).is_some()
    }

    fn ask_to_send_keys(&self) {
        let _ = connect(true);
    }

    fn watch_mouse(&self, on: bool) -> bool {
        let watch = on.then(|| MouseWatch::start(self.events.clone())).flatten();
        let listens = watch.is_some();
        self.mouse.replace(watch);
        listens
    }

    fn watch_clicks(&self, on: bool) {
        self.clicks.turn(on, &self.events);
    }

    fn game_window(&self) -> Option<Bounds<f64>> {
        screen::frontmost_window()
    }

    fn cursor(&self) -> Option<Point<f64>> {
        screen::cursor()
    }

    fn screen_at(&self, at: Point<f64>, cx: &App) -> Option<Screen> {
        screen::screen_at(at, cx)
    }

    fn pass_mouse(&self, title: &str) {
        screen::pass_mouse(title);
    }

    fn move_window(&self, title: &str, to: Bounds<f64>) {
        screen::move_window(title, to);
    }

    fn show_window(&self, title: &str) {
        screen::show_window(title);
    }

    fn hide_window(&self, title: &str) {
        screen::hide_window(title);
    }

    #[cfg(target_os = "macos")]
    fn focus_window(&self, _: &str, window: AnyWindowHandle, cx: &mut AsyncApp) {
        let _ = window.update(cx, |_, window, _| window.activate_window());
    }

    /// GPUI presses `Alt` before it activates a window, and the game would get that key.
    #[cfg(target_os = "windows")]
    fn focus_window(&self, title: &str, _: AnyWindowHandle, _: &mut AsyncApp) {
        if let Ok(Some(window)) = winsafe::HWND::FindWindow(None, Some(title)) {
            window.SetForegroundWindow();
        }
    }

    /// The game stays the active app while a window of the overlay has the keyboard, and macOS
    /// gives the keyboard back when that window closes.
    #[cfg(target_os = "macos")]
    fn focus_game(&self) {}

    #[cfg(target_os = "windows")]
    fn focus_game(&self) {
        if let Some(window) = self.game_window.borrow().as_ref() {
            window.SetForegroundWindow();
        }
    }

    fn send(&self, strokes: &[Stroke]) {
        self.with_sender(|sender| {
            release_modifiers(sender, strokes);
            for stroke in strokes {
                // The next keys would act on another text when one fails.
                if send_stroke(sender, *stroke).is_err() {
                    return;
                }
            }
        });
    }

    fn read_clipboard(&self, cx: &App) -> Option<ClipboardItem> {
        // GPUI reads an empty clipboard and a clipboard that it cannot open in the same way.
        #[cfg(target_os = "windows")]
        drop(winsafe::HWND::NULL.OpenClipboard().ok()?);
        let item = cx.read_from_clipboard();
        Some(item.unwrap_or_else(|| ClipboardItem::new_string(String::new())))
    }

    fn write_clipboard(&self, item: ClipboardItem, cx: &App) {
        cx.write_to_clipboard(item);
    }
}

fn game_of(name: &str) -> Option<Game> {
    GAMES
        .into_iter()
        .find_map(|(known, game)| (known == name).then_some(game))
}

/// Releases the modifiers that the user holds, because Windows adds them to each key that an app
/// sends. The left and the right key of a modifier are different keys. `Ctrl` and `Alt` stay down
/// for a copy of an item, which works with them too. The user can then hold them and press the key
/// of the overlay on one item after the other. For a stash tab, all modifiers stay: the user holds
/// `Ctrl` for the next step of the wheel.
#[cfg(target_os = "windows")]
fn release_modifiers(sender: &mut Enigo, strokes: &[Stroke]) {
    use winsafe::{GetAsyncKeyState, co::VK};
    if matches!(strokes, [Stroke::PreviousTab | Stroke::NextTab]) {
        return;
    }
    for (code, key) in [
        (VK::LCONTROL, Key::LControl),
        (VK::RCONTROL, Key::RControl),
        (VK::LMENU, Key::LMenu),
        (VK::RMENU, Key::RMenu),
        (VK::LSHIFT, Key::LShift),
        (VK::RSHIFT, Key::RShift),
    ] {
        let is_shift = matches!(key, Key::LShift | Key::RShift);
        let stays = strokes == [Stroke::CopyItem] && !is_shift;
        if GetAsyncKeyState(code) && !stays {
            let _ = sender.key(key, Direction::Release);
        }
    }
}

/// Does nothing: on macOS, each key that the overlay sends has its own modifiers.
#[cfg(target_os = "macos")]
const fn release_modifiers(_: &mut Enigo, _: &[Stroke]) {}

fn send_stroke(sender: &mut Enigo, stroke: Stroke) -> InputResult<()> {
    match stroke {
        Stroke::Enter => sender.key(Key::Return, Direction::Click),
        Stroke::SelectAll => send_with(sender, PASTE_MODIFIER, KEY_A),
        Stroke::Paste => send_with(sender, PASTE_MODIFIER, KEY_V),
        #[cfg(target_os = "windows")]
        Stroke::CopyItem if winsafe::GetAsyncKeyState(winsafe::co::VK::CONTROL) => {
            sender.key(KEY_C, Direction::Click)
        }
        // The game has the same keys on both systems.
        Stroke::CopyItem => send_with(sender, Key::Control, KEY_C),
        Stroke::PreviousTab => sender.key(Key::LeftArrow, Direction::Click),
        Stroke::NextTab => sender.key(Key::RightArrow, Direction::Click),
    }
}

/// Sends `key` with `modifier`. It always releases the modifier.
fn send_with(sender: &mut Enigo, modifier: Key, key: Key) -> InputResult<()> {
    sender.key(modifier, Direction::Press)?;
    let sent = sender.key(key, Direction::Click);
    sender.key(modifier, Direction::Release)?;
    sent
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use global_hotkey::hotkey::{Code, Modifiers};
    use pob_core::Game;
    use pob_session::settings::overlay::{KeyModifiers, OverlayKey};

    use super::{game_of, hot_key, key_code};

    #[test]
    fn the_system_knows_each_key_that_the_overlay_accepts() {
        let held = KeyModifiers {
            ctrl: true,
            alt: true,
            shift: false,
        };
        let characters = ('A'..='Z').chain('0'..='9').chain("`-=[]\\;',./".chars());
        let functions = (1..=24).map(|number| format!("F{number}"));
        let words = [
            "Space",
            "Tab",
            "Backspace",
            "Enter",
            "Esc",
            "Home",
            "End",
            "PageUp",
            "PageDown",
            "Insert",
            "Delete",
            "Up",
            "Down",
            "Left",
            "Right",
        ];
        let names = characters
            .map(|character| character.to_string())
            .chain(functions)
            .chain(words.map(str::to_owned));
        let mut known = HashSet::new();
        let mut codes = HashSet::new();
        for name in names {
            let key = OverlayKey::new(held, &name).ok().and_then(hot_key);
            assert!(
                key.is_some_and(|key| {
                    key.mods == Modifiers::CONTROL | Modifiers::ALT && known.insert(key.key)
                }),
                "{name}"
            );
            // A keyboard of macOS has no key after F20.
            let has_code = !cfg!(target_os = "macos")
                || !["F21", "F22", "F23", "F24"].contains(&name.as_str());
            let code = OverlayKey::new(held, &name).ok().and_then(key_code);
            assert_eq!(
                code.is_some_and(|code| codes.insert(code)),
                has_code,
                "{name}"
            );
        }
        for (text, code) in [
            ("Ctrl+D", Code::KeyD),
            ("Ctrl+Alt+W", Code::KeyW),
            ("Ctrl+1", Code::Digit1),
            ("Ctrl+`", Code::Backquote),
            ("Shift+Space", Code::Space),
            ("PageUp", Code::PageUp),
            ("F11", Code::F11),
        ] {
            let key = text.parse::<OverlayKey>().ok().and_then(hot_key);
            assert_eq!(key.map(|key| key.key), Some(code), "{text}");
        }
    }

    #[test]
    fn only_the_two_games_are_games() {
        let games = super::GAMES.map(|(name, _)| game_of(name));
        assert_eq!(games, [Some(Game::Poe1), Some(Game::Poe2)]);
        for name in [
            "",
            "Path of Exile 3",
            "Path of Exile - Wiki",
            "com.GGG.PathOfExile22",
        ] {
            assert_eq!(game_of(name), None);
        }
    }
}
