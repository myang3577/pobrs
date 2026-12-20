//! Mouse buttons as the user pressed them.
//!
//! On macOS, GPUI delivers a Ctrl+Left press and its release as the Right button without Ctrl,
//! because `AppKit` makes Ctrl+click a secondary click. Upstream Path of Building gives Ctrl+click
//! its own actions (zoom in, toggle a socket group, allocate in weapon set 1), so the app restores
//! the Left button while the Ctrl key is down. A real right click with Ctrl keeps Ctrl, and other
//! platforms always report Ctrl, so the rule changes nothing there.

use gpui::{
    App, ClickEvent, Global, Modifiers, ModifiersChangedEvent, MouseButton, MouseDownEvent,
    MouseUpEvent, Window,
};

/// Whether the Ctrl key is down in the active window.
#[derive(Default)]
struct ControlKey(bool);

impl Global for ControlKey {}

/// Keeps the state of the Ctrl key from a modifier change in the active window.
pub(crate) fn track_modifiers(event: &ModifiersChangedEvent, cx: &mut App) {
    cx.set_global(ControlKey(event.modifiers.control));
}

/// Takes the state of the Ctrl key when `window` becomes active, and clears it when the window
/// becomes inactive: an inactive window gets no modifier changes.
pub(crate) fn track_activation(window: &Window, cx: &mut App) {
    cx.set_global(ControlKey(
        window.is_window_active() && window.modifiers().control,
    ));
}

/// Whether the Ctrl key is down in the active window.
#[must_use]
pub(crate) fn control_held(cx: &App) -> bool {
    cx.try_global::<ControlKey>().is_some_and(|key| key.0)
}

/// The button and modifiers that the user used: a Right button without Ctrl while the Ctrl key is
/// down is a Ctrl+Left click.
fn user_button(button: MouseButton, modifiers: Modifiers, cx: &App) -> (MouseButton, Modifiers) {
    if button == MouseButton::Right && !modifiers.control && control_held(cx) {
        let modifiers = Modifiers {
            control: true,
            ..modifiers
        };
        return (MouseButton::Left, modifiers);
    }
    (button, modifiers)
}

/// `event` with the button and modifiers that the user pressed.
#[must_use]
pub(crate) fn pressed(event: &MouseDownEvent, cx: &App) -> MouseDownEvent {
    let (button, modifiers) = user_button(event.button, event.modifiers, cx);
    MouseDownEvent {
        button,
        modifiers,
        ..*event
    }
}

/// `event` with the button and modifiers that the user released.
#[must_use]
pub(crate) fn released(event: &MouseUpEvent, cx: &App) -> MouseUpEvent {
    let (button, modifiers) = user_button(event.button, event.modifiers, cx);
    MouseUpEvent {
        button,
        modifiers,
        ..*event
    }
}

/// The modifiers of a Ctrl+Left click that arrives as a secondary click, for an `on_aux_click`
/// listener. GPUI runs `on_click` only for the Left button, so a macOS Ctrl+click needs this.
/// `None` for a real right or middle click.
#[must_use]
pub(crate) fn ctrl_click_modifiers(event: &ClickEvent, cx: &App) -> Option<Modifiers> {
    let ClickEvent::Mouse(click) = event else {
        return None;
    };
    let down = pressed(&click.down, cx);
    (down.button == MouseButton::Left).then_some(down.modifiers)
}
