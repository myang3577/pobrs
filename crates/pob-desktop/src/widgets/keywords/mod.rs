//! Keyword popups, as in the game: while Alt is held, [`KeywordText`] underlines the keywords of
//! the glossary of the game, and hovering one opens a popup with its definition. The links in a
//! definition are keywords too, up to [`MAX_DEPTH`](state::MAX_DEPTH) popups. Releasing Alt,
//! pressing Escape, or leaving the window closes the popups.
//!
//! The root view of a window sets the glossary of the window with [`set_glossary`], routes its
//! events with [`route_events`], calls [`track_activation`] when the window activation changes,
//! and renders one [`KeywordOverlay`].

#[cfg(test)]
mod gem_tests;
mod hover;
mod lock;
mod overlay;
mod state;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
mod text;
mod visual_lines;

use gpui::{App, InteractiveElement, KeyBinding, actions};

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
    ]
);

/// Binds Escape, which comes with Alt while popups are open.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(
        "alt-escape",
        ClosePopups,
        Some(SHELL_CONTEXT),
    )]);
}

/// `root` with the listeners of the Alt key and of [`ClosePopups`].
pub(crate) fn route_events<E: InteractiveElement>(root: E) -> E {
    root.on_modifiers_changed(state::track_modifiers)
        .on_action(|_: &ClosePopups, window, cx| {
            if !state::close_popups(window, cx) {
                cx.propagate();
            }
        })
}
