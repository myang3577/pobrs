//! Whether the rail shows the names of its pages or only their icons. All windows share one state,
//! which the settings keep for the next launch.

use gpui::{App, Context, Global, Subscription};
use pob_session::BuildSession;

/// Whether the rail shows the names.
struct RailExpanded(bool);

impl Global for RailExpanded {}

/// Reads the state of the last launch from the settings of `session`, once per launch.
pub(in crate::app) fn restore(session: &BuildSession, cx: &mut App) {
    if !cx.has_global::<RailExpanded>() {
        set_expanded(session.rail_expanded(), cx);
    }
}

/// Whether the rail shows the names.
pub(crate) fn is_expanded(cx: &App) -> bool {
    cx.try_global::<RailExpanded>().is_none_or(|rail| rail.0)
}

/// Expands or collapses the rail of every window.
pub(in crate::app) fn set_expanded(expanded: bool, cx: &mut App) {
    cx.set_global(RailExpanded(expanded));
}

/// Draws the view again when the rail expands or collapses.
pub(in crate::app) fn observe<V: 'static>(cx: &mut Context<V>) -> Subscription {
    cx.observe_global::<RailExpanded>(|_, cx| cx.notify())
}
