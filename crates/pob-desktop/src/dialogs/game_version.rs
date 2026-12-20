//! The prompt to convert a build for another game version before it opens (upstream
//! `buildMode:OpenConversionPopup`, titled "Game Version").

use gpui::{App, IntoElement, Window, div, prelude::*, px};
use rubigo::{Button, Modal};

/// The info text of upstream.
const INFO: &str = "Info: You are trying to load a build created for a version of Path of Exile \
    that is not supported by us. You will have to convert it to the current game version to load \
    it. To use a build newer than the current supported game version, you may have to update. To \
    use a build older than the current supported game version, we recommend loading it in an \
    older version of Path of Building Community instead.";

/// The warning text of upstream.
const WARNING: &str = "Warning: Converting a build to a different game version may have side \
    effects. For example, if the passive tree has changed, then some passives may be \
    deallocated. You should create a backup copy of the build before proceeding.";

/// Renders the prompt. `convert_to` is the tree version that the convert button names.
pub fn render_game_version_modal(
    convert_to: &str,
    on_convert: impl Fn(&mut Window, &mut App) + 'static,
    on_cancel: impl Fn(&mut Window, &mut App) + Clone + 'static,
) -> impl IntoElement {
    let cancel_button = on_cancel.clone();
    Modal::new("game-version-modal", "Game Version")
        .w(px(580.))
        .on_close(on_cancel)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(INFO)
                .child(WARNING),
        )
        .footer(
            Button::new("game-version-convert", format!("Convert to {convert_to}"))
                .on_click(move |_, window, cx| on_convert(window, cx)),
        )
        .footer(
            Button::new("game-version-cancel", "Cancel")
                .on_click(move |_, window, cx| cancel_button(window, cx)),
        )
}
