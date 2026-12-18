//! `Loadouts` help modal explaining automatic loadout rules.

use gpui::{App, IntoElement, ParentElement, Styled, Window, div, px, relative};
use rubigo::{Modal, Theme};

/// Renders the `Loadouts` help modal.
#[must_use]
pub fn render_loadouts_help_modal(
    on_close: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let theme = Theme::get(cx);
    Modal::new("loadouts-help-modal", "Loadouts")
        .w(px(560.))
        .on_close(on_close)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .text_size(theme.text.size)
                .line_height(relative(theme.text.line_height))
                .child(
                    "Loadouts can be selected from the dropdown in the top bar. Selecting a \
                     Loadout loads all four sets at once. Loadouts are registered automatically \
                     based on one of three rules:",
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .pl(px(16.))
                        .child("1. All four sets share the same name, e.g. \"Leveling\".")
                        .child(
                            "2. All four sets share the same alphanumeric identifier inside \
                             braces { }, e.g. \"Leveling Tree {1}\" and \"Early Game {1,2}\". \
                             The Loadout name in the dropdown comes from the Tree spec.",
                        )
                        .child(
                            "3. If a set type (other than the passive tree) has only one set, \
                             e.g. \"Default\" config set, it belongs to every Loadout.",
                        ),
                )
                .child(
                    "Use \"Manage\" to create, rename, copy, customize, delete, or reorder \
                     Loadouts. Use \"Sync\" to refresh the Loadouts list.",
                ),
        )
}
