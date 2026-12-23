//! Keyword popups, as in the game: while Alt is held, [`KeywordText`] underlines the keywords of
//! the glossary of the game with dots, and hovering one opens a popup with its definition. The
//! links in a definition are keywords too, up to [`MAX_DEPTH`](state::MAX_DEPTH) popups. Releasing
//! Alt, pressing Escape, or leaving the window closes the popups. Alt+click on a keyword or a popup
//! pins the popup: it stays open, the pointer drags it, and its close button closes it. A tap of
//! Alt or Alt+Escape closes all pinned popups.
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

use gpui::{App, InteractiveElement, KeyBinding, ParentElement, actions, canvas};

pub(crate) use self::lock::{LockStep, LockSync, TooltipLock};
pub use self::overlay::KeywordOverlay;
pub(crate) use self::state::{is_inspecting, set_glossary, track_activation};
pub use self::text::KeywordText;
use crate::actions::SHELL_CONTEXT;

actions!(
    keywords,
    [
        /// Close the keyword popups.
        ClosePopups,
        /// Close the pinned keyword popups.
        ClosePins,
    ]
);

/// Binds Escape, which comes with Alt while popups are open, and a press and release of Alt alone.
/// Both close the pinned popups.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("alt-escape", ClosePopups, Some(SHELL_CONTEXT)),
        KeyBinding::new("alt", ClosePins, Some(SHELL_CONTEXT)),
    ]);
}

/// `root` with the listeners of the Alt key, of [`ClosePopups`] and [`ClosePins`], and of the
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
    .on_action(|_: &ClosePins, window, cx| {
        pin::close_on_tap(window, cx);
        // The release of Alt must still reach `track_modifiers`.
        cx.propagate();
    })
}
