//! About and keyboard shortcuts modal (`AboutFooter.tsx`).

use gpui::{App, FontWeight, IntoElement, Window, div, prelude::*, px};
use rubigo::{Modal, SectionHeader, Theme};

const SHORTCUTS: &[(&str, &str)] = &[
    (
        "Ctrl/Cmd+1 to 7",
        "Open the Tree, Skills, Items, Calcs, Configuration, Notes, or Party tab",
    ),
    (
        "Ctrl/Cmd+I",
        "Open the Import/Export tab with the focus in the import box",
    ),
    ("Ctrl/Cmd+S", "Save the build"),
    ("Ctrl/Cmd+Z", "Undo"),
    ("Ctrl/Cmd+Shift+Z or Ctrl+Y", "Redo"),
    ("Escape", "Close a dialog"),
    ("F1 or ?", "Show or hide About and help"),
];

/// Renders the About and keyboard shortcuts modal.
pub fn render_about_modal(
    app_version: Option<&str>,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let theme = Theme::get(cx);
    let heading = match app_version {
        Some(version) => format!("pobrs v{version}"),
        None => "pobrs".to_owned(),
    };

    Modal::new("about-modal", "About")
        .w(px(580.))
        .on_close(on_close)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.colors.text)
                        .child(heading),
                )
                .child(
                    div()
                        .text_color(theme.colors.text_muted)
                        .child("Based on Path of Building Community Fork"),
                ),
        )
        .child(SectionHeader::new("Help"))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .text_size(px(13.))
                .children(SHORTCUTS.iter().map(|&(combo, action)| {
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(12.))
                        .child(
                            div()
                                .w(px(195.))
                                .flex_none()
                                .font_family(theme.text.mono_family.clone())
                                .text_size(px(12.))
                                .text_color(theme.colors.text)
                                .child(combo),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_color(theme.colors.text_muted)
                                .child(action),
                        )
                })),
        )
}
