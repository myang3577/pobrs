//! The update row of the About dialog, the only update control on Windows, which has no menu bar:
//! the state with the progress of a download, the button of the next step, and the Automatic
//! Updates check box.

use gpui::{App, IntoElement, div, prelude::*, px};
use rubigo::{Button, Checkbox, ProgressBar, Theme};

use crate::windows::updates::{self, text, text::UpdateCommand};

/// The update row. A development build shows that it does not update itself.
pub(super) fn render_update_row(cx: &App) -> impl IntoElement {
    let theme = Theme::get(cx);
    let row = div()
        .debug_selector(|| "about-updates".to_owned())
        .flex()
        .items_center()
        .gap(px(10.))
        .text_size(px(14.));
    let Some(status) = updates::status(cx) else {
        return row.child(
            div()
                .text_color(theme.colors.text_muted)
                .child("Automatic updates are unavailable in development builds."),
        );
    };
    let (label, command) = text::about_button(&status, updates::install_failed(cx));
    row.child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .text_color(theme.colors.text_muted)
            .child(text::about_status(&status, updates::has_checked(cx)))
            .children(text::progress_toast(&status).map(|(_, percent)| {
                ProgressBar::new("about-update-progress", "Downloading update", percent)
            })),
    )
    .child(
        Button::new("about-update", label)
            .compact()
            .disabled(command == UpdateCommand::Wait)
            .on_click(move |_, _, cx| updates::run(command, cx)),
    )
    .child(
        Checkbox::new(
            "about-auto-update",
            "Download updates automatically",
            updates::is_automatic(cx),
        )
        .on_change(|enabled, _, cx| updates::set_automatic(*enabled, cx)),
    )
}
