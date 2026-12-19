//! Held keys. The platform repeats the key-down event of a held key, and GPUI does not tell an
//! action that its keystroke is a repeat. Shortcuts that toggle, switch, close, or save act on the
//! first press only, as the old UI ignored `event.repeat`.

use gpui::{App, Global, Keystroke};

/// The last keystroke while its key is down, and whether it repeats the keystroke before it.
#[derive(Default)]
struct HeldKey {
    keystroke: Option<Keystroke>,
    repeat: bool,
}

impl Global for HeldKey {}

/// Starts to watch the keystrokes of all windows. Later calls do nothing: a second interceptor
/// would see each keystroke as a repeat of itself.
pub(crate) fn init(cx: &mut App) {
    if cx.has_global::<HeldKey>() {
        return;
    }
    cx.set_global(HeldKey::default());
    // Interceptors run before the key bindings, so the actions of a keystroke see its state.
    cx.intercept_keystrokes(|event, _, cx| {
        let held = cx.global_mut::<HeldKey>();
        held.repeat = held.keystroke.as_ref() == Some(&event.keystroke);
        held.keystroke = Some(event.keystroke.clone());
    })
    .detach();
}

/// Ends the held key when a key goes up or a modifier changes: the next key-down is a new press.
/// macOS sends no key-up for a key pressed with Cmd, so a modifier change also ends it.
pub(crate) fn release(cx: &mut App) {
    if cx.has_global::<HeldKey>() {
        *cx.global_mut::<HeldKey>() = HeldKey::default();
    }
}

/// Whether the keystroke that the app handles now repeats a held key.
pub(crate) fn is_repeat(cx: &App) -> bool {
    cx.try_global::<HeldKey>().is_some_and(|held| held.repeat)
}
