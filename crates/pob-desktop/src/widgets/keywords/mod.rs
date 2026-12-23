//! Keyword popups and pinned tooltips, as in the game. [`KeywordText`] underlines the keywords of
//! the glossary with dots. While Alt is held, hovering one opens a popup with its definition, whose
//! links open the next popups. Releasing Alt, Escape, or leaving the window closes them. Alt+click
//! pins a popup, and a tap of Alt pins the keyword or the tooltip under the pointer. With nothing
//! new to pin, a tap closes the pinned popups, as Alt+Escape does.
//!
//! The root view of a window sets the glossary of the window with [`set_glossary`], routes its
//! events with [`route_events`], calls [`track_activation`] when the window activation changes,
//! and renders one [`KeywordOverlay`].

#[cfg(test)]
mod gem_tests;
mod hover;
mod lock;
mod overlay;
mod pin;
#[cfg(test)]
mod pin_tests;
mod state;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
mod text;
mod underline;
mod visual_lines;

use gpui::{App, InteractiveElement, KeyBinding, ParentElement, Window, actions, canvas};

pub(crate) use self::lock::{LockStep, LockSync, TooltipCard, TooltipLock};
pub use self::overlay::KeywordOverlay;
pub(crate) use self::state::{is_inspecting, set_glossary, track_activation};
pub use self::text::KeywordText;
use crate::actions::SHELL_CONTEXT;

actions!(
    keywords,
    [
        /// Close the keyword popups.
        ClosePopups,
        /// Pin what is under the pointer, else close the pinned popups.
        TapAlt,
    ]
);

/// Whether `card` is pinned in `window` where it was, so that the same tooltip of the hovered
/// element would only draw behind it.
pub(crate) fn is_pinned_in_place(card: &impl TooltipCard, window: &Window, cx: &App) -> bool {
    pin::is_pinned_in_place(&lock::pin_id(card), window, cx)
}

/// Binds Escape, which comes with Alt while popups are open, and a press and release of Alt alone.
/// Both close the pinned popups, but Alt first pins what is under the pointer.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("alt-escape", ClosePopups, Some(SHELL_CONTEXT)),
        KeyBinding::new("alt", TapAlt, Some(SHELL_CONTEXT)),
    ]);
}

/// `root` with the listeners of the Alt key, of [`ClosePopups`] and [`TapAlt`], and of the
/// presses on the popups.
/// Call it before `root` gets children: the presses on the popups need the first listener.
pub(crate) fn route_events<E: InteractiveElement + ParentElement>(root: E) -> E {
    root.child(canvas(
        |_, _, _| (),
        |_, (), window, _| pin::listen_presses(window),
    ))
    .on_modifiers_changed(state::track_modifiers)
    .on_action(|_: &ClosePopups, window, cx| {
        let closed_popups = state::close_popups(window, cx);
        let closed_pins = pin::close_all(window, cx);
        if !closed_popups && !closed_pins {
            cx.propagate();
        }
    })
    .on_action(|_: &TapAlt, window, cx| {
        pin::tap(window, cx);
        // The release of Alt must still reach `track_modifiers`.
        cx.propagate();
    })
}
