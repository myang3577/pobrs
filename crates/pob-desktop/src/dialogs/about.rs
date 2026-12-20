//! About and keyboard shortcuts modal.

use gpui::{App, FontWeight, IntoElement, Window, div, prelude::*, px};
use rubigo::{Modal, SectionHeader, Theme};

/// The keys of the app, in the order of the upstream help file.
const SHORTCUTS: &[(&str, &str)] = &[
    (
        "Ctrl+1 to 8",
        "Open the Tree, Skills, Items, Calcs, Configuration, Notes, Party, or Agent tab",
    ),
    (
        "Cmd+1 to 8, or Cmd+9",
        "Select window tab 1 to 8, or the last window tab (macOS)",
    ),
    (
        "Ctrl/Cmd+I",
        "Open the Import/Export tab with the focus in the import box",
    ),
    ("Ctrl/Cmd+N", "New window, or new build in Saved builds"),
    ("Ctrl/Cmd+S", "Save the build, or name it in Saved builds"),
    (
        "Ctrl+W",
        "Close the build (asks to save changes) and open Saved builds",
    ),
    ("Cmd+W", "Close the window (asks to save changes) (macOS)"),
    (
        "Cmd+M or Cmd+H",
        "Minimize the window, or hide pobrs (macOS)",
    ),
    ("Ctrl+Cmd+F", "Enter or exit full screen (macOS)"),
    ("Ctrl/Cmd+Z", "Undo"),
    ("Ctrl/Cmd+Shift+Z or Ctrl+Y", "Redo"),
    (
        "Ctrl/Cmd+C, X, V",
        "Copy, cut, or paste the selected build (in Saved builds)",
    ),
    ("F2", "Rename the selected build (in Saved builds)"),
    ("Enter", "Load or open the selected build (in Saved builds)"),
    ("Delete", "Delete the selected build (in Saved builds)"),
    (
        "Ctrl/Cmd and +, -, 0, or mouse wheel",
        "Zoom the notes in, out, or back",
    ),
    ("Escape", "Close a dialog"),
    ("F1 or ?", "Show or hide About and help"),
    ("Ctrl+M", "Manage the passive trees"),
    ("Drag", "Pan the passive tree"),
    ("Mouse wheel", "Zoom the passive tree"),
    ("Click a node", "Allocate a path, or unallocate a node"),
    (
        "Hold 1/I, 2/S, or 3/D and click a node",
        "Choose Intelligence, Strength, or Dexterity for attribute nodes (PoE 2)",
    ),
    (
        "Right-click a node",
        "Change the attribute, tattoo, or jewel of a node",
    ),
    ("Search nodes box", "Search nodes by name or stat"),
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
                .children(
                    SHORTCUTS
                        .iter()
                        .enumerate()
                        .map(|(index, &(combo, action))| {
                            div()
                                .debug_selector(move || format!("about-shortcut-{index}"))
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
                        }),
                ),
        )
}
