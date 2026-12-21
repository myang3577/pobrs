//! Held keys. The platform repeats the key-down event of a held key, and GPUI does not tell an
//! action that its keystroke is a repeat. Shortcuts that toggle, switch, close, or save act on the
//! first press only, as the old UI ignored `event.repeat`.
//!
//! macOS marks each repeat itself. It sends no key-up for a key pressed with Cmd, so two taps of
//! Cmd+D with Cmd held are two presses with no key-up between. The other platforms send a key-up
//! after each press, so a key-down of the last keystroke with no key-up between is a repeat.

use gpui::{App, Global, Keystroke};
#[cfg(not(target_os = "macos"))]
use gpui::{Div, InteractiveElement, Stateful};

/// Whether the keystroke that the app handles now repeats a held key.
#[derive(Default)]
struct HeldKey {
    repeat: bool,
    /// The last keystroke while its key is down.
    #[cfg(not(target_os = "macos"))]
    keystroke: Option<Keystroke>,
    /// Whether the next keystroke is a repeat, as tests have no `AppKit` events.
    #[cfg(all(target_os = "macos", test))]
    next_repeats: bool,
}

impl Global for HeldKey {}

/// Starts to watch the keystrokes of all windows. Later calls do nothing: on the platforms that
/// compare keystrokes, a second interceptor would see each keystroke as a repeat of itself.
pub(crate) fn init(cx: &mut App) {
    if cx.has_global::<HeldKey>() {
        return;
    }
    cx.set_global(HeldKey::default());
    // Interceptors run before the key bindings, so the actions of a keystroke see its state.
    cx.intercept_keystrokes(|event, _, cx| {
        let repeat = repeats(&event.keystroke, cx);
        cx.global_mut::<HeldKey>().repeat = repeat;
    })
    .detach();
}

/// GPUI dispatches a keystroke while `AppKit` handles its event, so the current event is the
/// key-down of the keystroke.
#[cfg(all(target_os = "macos", not(test)))]
fn repeats(_: &Keystroke, _: &mut App) -> bool {
    use objc2_app_kit::{NSApplication, NSEventType};

    objc2::MainThreadMarker::new()
        .and_then(|main_thread| NSApplication::sharedApplication(main_thread).currentEvent())
        // `isARepeat` is valid only for key events.
        .is_some_and(|event| event.r#type() == NSEventType::KeyDown && event.isARepeat())
}

#[cfg(all(target_os = "macos", test))]
fn repeats(_: &Keystroke, cx: &mut App) -> bool {
    std::mem::take(&mut cx.global_mut::<HeldKey>().next_repeats)
}

#[cfg(not(target_os = "macos"))]
fn repeats(keystroke: &Keystroke, cx: &mut App) -> bool {
    let held = cx.global_mut::<HeldKey>();
    let repeat = held.keystroke.as_ref() == Some(keystroke);
    held.keystroke = Some(keystroke.clone());
    repeat
}

/// Marks the next keystroke as a repeat of a held key, as `AppKit` marks it.
#[cfg(all(target_os = "macos", test))]
pub(crate) fn mark_next_repeat(cx: &mut App) {
    cx.global_mut::<HeldKey>().next_repeats = true;
}

/// Ends the held key when a key goes up or a modifier changes: the next key-down is a new press.
#[cfg(not(target_os = "macos"))]
pub(crate) fn end_on_release(root: Stateful<Div>) -> Stateful<Div> {
    root.capture_key_up(|_, _, cx| release(cx))
        .on_modifiers_changed(|_, _, cx| release(cx))
}

#[cfg(not(target_os = "macos"))]
fn release(cx: &mut App) {
    if cx.has_global::<HeldKey>() {
        *cx.global_mut::<HeldKey>() = HeldKey::default();
    }
}

/// Whether the keystroke that the app handles now repeats a held key.
pub(crate) fn is_repeat(cx: &App) -> bool {
    cx.try_global::<HeldKey>().is_some_and(|held| held.repeat)
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, FocusHandle, IntoElement, KeyBinding, Render, TestAppContext, VisualTestContext,
        Window, actions, div, prelude::*,
    };
    #[cfg(not(target_os = "macos"))]
    use gpui::{KeyUpEvent, Keystroke};

    actions!(key_repeat_test, [Press]);

    /// Counts the presses of `ctrl-d` that are no repeats, as a shortcut does.
    struct Counter {
        focus: FocusHandle,
        presses: usize,
    }

    impl Render for Counter {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let root = div()
                .id("counter")
                .track_focus(&self.focus)
                .on_action(cx.listener(|this, _: &Press, _, cx| {
                    if !super::is_repeat(cx) {
                        this.presses += 1;
                    }
                }));
            #[cfg(not(target_os = "macos"))]
            let root = super::end_on_release(root);
            root
        }
    }

    fn open(cx: &mut TestAppContext) -> (gpui::Entity<Counter>, &mut VisualTestContext) {
        cx.update(|cx| {
            super::init(cx);
            cx.bind_keys([KeyBinding::new("ctrl-d", Press, None)]);
        });
        let (counter, cx) = cx.add_window_view(|_, cx| Counter {
            focus: cx.focus_handle(),
            presses: 0,
        });
        let focus = counter.read_with(cx, |counter, _| counter.focus.clone());
        cx.update(|window, cx| window.focus(&focus, cx));
        (counter, cx)
    }

    fn presses(counter: &gpui::Entity<Counter>, cx: &mut VisualTestContext) -> usize {
        counter.read_with(cx, |counter, _| counter.presses)
    }

    /// The platform repeats the key-down of a held key with no key-up between.
    #[cfg(not(target_os = "macos"))]
    #[gpui::test]
    fn a_held_key_acts_once_and_a_new_press_acts_again(cx: &mut TestAppContext) {
        let (counter, cx) = open(cx);
        cx.simulate_keystrokes("ctrl-d ctrl-d ctrl-d");
        assert_eq!(presses(&counter, cx), 1, "the repeats do not act");
        let keystroke = Keystroke::parse("ctrl-d");
        assert!(keystroke.is_ok());
        if let Ok(keystroke) = keystroke {
            cx.simulate_event(KeyUpEvent { keystroke });
        }
        cx.simulate_keystrokes("ctrl-d");
        assert_eq!(presses(&counter, cx), 2, "a new press acts");
    }

    /// `AppKit` marks the key-down events of a held key as repeats. It sends no key-up for a key
    /// pressed with a modifier, so a second tap with the modifier held is a new press.
    #[cfg(target_os = "macos")]
    #[gpui::test]
    fn a_held_key_acts_once_and_a_new_press_acts_again(cx: &mut TestAppContext) {
        let (counter, cx) = open(cx);
        cx.simulate_keystrokes("ctrl-d");
        for _ in 0..3 {
            cx.update(|_, cx| super::mark_next_repeat(cx));
            cx.simulate_keystrokes("ctrl-d");
        }
        assert_eq!(presses(&counter, cx), 1, "the repeats do not act");
        cx.simulate_keystrokes("ctrl-d");
        assert_eq!(presses(&counter, cx), 2, "a new press acts");
    }
}
