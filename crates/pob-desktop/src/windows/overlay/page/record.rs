//! The recording of a key: the user clicks a key button and presses the key.

use gpui::{Context, FocusHandle, Keystroke, Subscription, Window};
use pob_session::settings::overlay::{KeyModifiers, OverlayAction, OverlayKey, OverlayKeyError};

use super::OverlayPage;

/// What a key button changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KeyTarget {
    /// The key of an action.
    Action(OverlayAction),
    /// The key of the chat row with this ID.
    Chat(usize),
}

/// The recording of the key of a button. It ends when the button loses the focus.
pub(super) struct Recording {
    target: KeyTarget,
    _blur: Subscription,
    /// Takes the key before the keys of the app and the controls get it.
    _keys: Subscription,
}

/// The name of the key that opens the system menu: Cmd on macOS, Win on Windows.
const PLATFORM_KEY: &str = if cfg!(target_os = "macos") {
    "Cmd"
} else {
    "Win"
};

/// The key of `keystroke`.
pub(in crate::windows::overlay) fn overlay_key(
    keystroke: &Keystroke,
) -> Result<OverlayKey, OverlayKeyError> {
    let held = keystroke.modifiers;
    if held.platform {
        let key = keystroke.key.to_uppercase();
        return Err(OverlayKeyError::Unknown(format!("{PLATFORM_KEY}+{key}")));
    }
    let modifiers = KeyModifiers {
        ctrl: held.control,
        alt: held.alt,
        shift: held.shift,
    };
    OverlayKey::new(modifiers, &keystroke.key)
}

fn refused_message(key: OverlayKey) -> String {
    format!("Your system or another app uses {key}. Pick another key.")
}

/// Whether `keystroke` leaves the button, as in the rest of the page.
fn leaves(keystroke: &Keystroke) -> bool {
    let held = keystroke.modifiers;
    keystroke.key == "tab" && !held.control && !held.alt && !held.platform
}

impl OverlayPage {
    pub(super) fn recording_target(&self) -> Option<KeyTarget> {
        self.recording.as_ref().map(|recording| recording.target)
    }

    /// Why `action` does not have the last key that the user picked, or why its key does not work.
    pub(super) fn action_error(&self, action: OverlayAction) -> Option<String> {
        let error = self.key_errors.get(&action).cloned();
        error.or_else(|| self.refused_error(self.settings.key(action)))
    }

    /// The error of a key that the overlay has in its settings and that the system refused.
    pub(super) fn refused_error(&self, key: OverlayKey) -> Option<String> {
        self.refused_keys
            .contains(&key)
            .then(|| refused_message(key))
    }

    /// The focus of the key button of `target`.
    pub(super) fn focus_of(&self, target: KeyTarget) -> Option<&FocusHandle> {
        match target {
            KeyTarget::Action(action) => {
                let index = OverlayAction::ALL
                    .iter()
                    .position(|entry| *entry == action)?;
                self.key_focus.get(index)
            }
            KeyTarget::Chat(id) => self.row(id).map(|row| &row.focus),
        }
    }

    pub(super) fn start_recording(
        &mut self,
        target: KeyTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(focus) = self.focus_of(target).cloned() else {
            return;
        };
        window.focus(&focus, cx);
        let blur = cx.on_blur(&focus, window, move |page, _, cx| {
            if page.recording_target() == Some(target) {
                page.stop_recording(cx);
            }
        });
        let own_window = window.window_handle();
        let page = cx.weak_entity();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() == own_window
                && focus.is_focused(window)
                && !leaves(&event.keystroke)
            {
                cx.stop_propagation();
                let _ = page.update(cx, |page, cx| {
                    page.press(target, &event.keystroke, window, cx);
                });
            }
        });
        self.recording = Some(Recording {
            target,
            _blur: blur,
            _keys: keys,
        });
        cx.notify();
    }

    fn stop_recording(&mut self, cx: &mut Context<Self>) {
        self.recording = None;
        cx.notify();
    }

    /// Ends the recording of `target` with the key that the user pressed.
    fn press(
        &mut self,
        target: KeyTarget,
        keystroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stop_recording(cx);
        if keystroke.key == "escape" {
            return;
        }
        self.follow(window, cx);
        let result = overlay_key(keystroke)
            .map_err(|error| error.to_string())
            .and_then(|key| self.set_key(target, key, window, cx));
        match target {
            KeyTarget::Action(action) => {
                self.key_errors.remove(&action);
                if let Err(error) = result {
                    self.key_errors.insert(action, error);
                }
            }
            KeyTarget::Chat(id) => {
                if let Err(error) = result {
                    self.set_row_error(id, error);
                }
            }
        }
    }

    /// Gives `key` to `target`, or tells why it cannot have it.
    fn set_key(
        &mut self,
        target: KeyTarget,
        key: OverlayKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let mut settings = self.settings.clone();
        let is_free = match target {
            KeyTarget::Action(action) => settings.set_key(action, key),
            KeyTarget::Chat(id) => self.row(id).map_or(Ok(()), |row| {
                settings.check_chat_key(key, row.games, self.saved_position(id))
            }),
        };
        is_free.map_err(|error| error.to_string())?;
        if !super::super::accepts_key(key, cx) {
            return Err(refused_message(key));
        }
        match target {
            KeyTarget::Action(_) => {
                // The change can free a key for a row.
                if self.save(settings, cx) {
                    self.save_rows(cx);
                }
            }
            KeyTarget::Chat(id) => {
                self.change_row(id, |row| row.key = Some(key), window, cx);
            }
        }
        Ok(())
    }
}
