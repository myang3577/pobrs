//! Class change confirmation modal.

use gpui::{App, IntoElement, Window, div, prelude::*, px};
use rubigo::{Button, Modal};

/// Renders the class-change confirmation dialog asking whether to reset the passive tree or
/// connect a path to the new class starting nodes.
pub fn render_class_change_modal(
    class_name: &str,
    on_continue: impl Fn(&mut Window, &mut App) + 'static,
    on_connect_path: impl Fn(&mut Window, &mut App) + 'static,
    on_cancel: impl Fn(&mut Window, &mut App) + Clone + 'static,
) -> impl IntoElement {
    let message = format!(
        "Changing class to {class_name} will reset your passive tree. This can be avoided by \
         connecting one of the {class_name} starting nodes to your tree."
    );
    let cancel_btn = on_cancel.clone();

    Modal::new("class-change-modal", "Class Change")
        .w(px(480.))
        .on_close(on_cancel)
        .child(div().child(message))
        .footer(
            Button::new("class-change-continue", "Continue")
                .primary()
                .danger()
                .on_click(move |_, window, cx| on_continue(window, cx)),
        )
        .footer(
            Button::new("class-change-connect", "Connect Path")
                .on_click(move |_, window, cx| on_connect_path(window, cx)),
        )
        .footer(
            Button::new("class-change-cancel", "Cancel")
                .on_click(move |_, window, cx| cancel_btn(window, cx)),
        )
}
