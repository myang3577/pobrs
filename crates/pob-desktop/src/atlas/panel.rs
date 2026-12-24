//! Whether the panel at the right of the atlas tree shows. All windows share one state, which
//! the settings keep for the next launch.

use gpui::{App, Context, Global};
use pob_session::BuildSession;

/// Whether the panel shows.
struct AtlasPanel {
    open: bool,
}

impl Global for AtlasPanel {}

/// Reads the state of the last launch from the settings of `session`, once per launch.
pub(crate) fn restore(session: &BuildSession, cx: &mut App) {
    if !cx.has_global::<AtlasPanel>() {
        set_open(session.atlas_panel_open(), cx);
    }
}

/// Whether the panel shows.
pub(crate) fn is_open(cx: &App) -> bool {
    cx.try_global::<AtlasPanel>().is_none_or(|panel| panel.open)
}

/// Shows or hides the panel of every window.
pub(crate) fn set_open(open: bool, cx: &mut App) {
    cx.set_global(AtlasPanel { open });
}

/// Calls `on_change` when the panel opens or closes.
pub(crate) fn observe<V: 'static>(
    on_change: fn(&mut V, &mut Context<V>),
    cx: &mut Context<V>,
) -> gpui::Subscription {
    cx.observe_global::<AtlasPanel>(on_change)
}
