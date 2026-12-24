//! Whether the panel at the right of the atlas tree shows, and the search at its top. All windows
//! share one state, which the settings keep for the next launch.

use gpui::{App, Context, Div, Entity, Global, div, prelude::*, px};
use pob_session::BuildSession;
use pob_tree_model::search::MatchStep;
use rubigo::{Button, IconName, TextInput};

use super::ToggleAtlasPanel;
use crate::tabs::tree::toolbar::panel::{Matches, search_field, search_steps};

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

/// The button that closes the open panel or opens the closed one.
pub(crate) fn toggle_button(cx: &App) -> Button {
    let (label, icon) = if is_open(cx) {
        ("Hide the panel", IconName::PanelRightClose)
    } else {
        ("Show the panel", IconName::PanelRightOpen)
    };
    Button::new("atlas-panel-toggle", label)
        .icon_only(icon)
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleAtlasPanel), cx))
}

/// The search of the panel, with the button that closes the panel.
pub(super) fn search_section<V: 'static>(
    input: &Entity<TextInput>,
    matches: &Matches<'_>,
    on_step: fn(&mut V, MatchStep, &mut Context<V>),
    cx: &Context<V>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(search_field(input, on_step, cx).flex_1().min_w_0())
                .child(toggle_button(cx)),
        )
        .children(search_steps(input, matches, on_step, cx))
}
