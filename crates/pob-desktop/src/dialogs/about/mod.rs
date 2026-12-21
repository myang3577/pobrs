//! The About dialog: the version, the link to the release notes, the updates, and the keys of the
//! app.

mod updates;

use gpui::{App, FontWeight, IntoElement, Window, div, prelude::*, px};
use rubigo::{Button, Modal, SectionHeader, Theme};

use updates::render_update_row;

/// The release notes of every version.
pub const RELEASES_URL: &str = "https://github.com/myang3577/pobrs/releases";

/// The keys of the app. "Mod" is Cmd on macOS and Ctrl on Windows. A context menu
/// shows the key of each of its entries.
const SHORTCUTS: &[(&str, &str)] = &[
    ("Mod+N", "New window with a new build"),
    ("Mod+O", "Open the Builds home page"),
    (
        "Mod+K",
        "Quick switcher: run a command, or go to a tab, a window, a saved build, or a part of the build",
    ),
    ("Mod+S", "Save the build, or name it in Save As"),
    ("Mod+Shift+S", "Save the build under a new name"),
    (
        "Mod+W",
        "Close the build (Ctrl+W), or the window (Cmd+W on macOS); both ask to save changes",
    ),
    ("Mod+Q", "Quit pobrs"),
    ("Mod+Z", "Undo"),
    (
        if cfg!(target_os = "macos") {
            "Mod+Shift+Z"
        } else {
            "Mod+Shift+Z or Ctrl+Y"
        },
        "Redo",
    ),
    (
        "Mod+F",
        "Search the current view: tree, item database, Calcs, Configuration, or the Builds home page",
    ),
    (
        "Mod+C",
        "Copy the hovered or selected object: a node, an item, or a socket group",
    ),
    (
        "Mod+V",
        "Paste an item or a socket group; a build code or link opens Import",
    ),
    ("Mod+X", "Cut the selected build (on the Builds home page)"),
    ("Delete or Backspace", "Delete the selected entry"),
    ("F2", "Rename the selected entry"),
    ("Enter", "Open the selected build (on the Builds home page)"),
    (
        "Escape",
        "Close a dialog, a menu, or a popup, or clear a search",
    ),
    (
        "Shift+F10 or the Menu key",
        "Open the context menu of the focused object",
    ),
    (
        "Mouse wheel or PageUp/PageDown",
        "Zoom the passive tree; Shift zooms 3 steps",
    ),
    ("E", "Edit the item of the hovered slot (Items)"),
    ("Ctrl+click", "Equip an item (Items)"),
    ("Double-click", "Open an item (Items)"),
];

/// Renders the About dialog.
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
        .child(
            Button::new("about-releases", "Release notes on GitHub")
                .on_click(|_, _, cx| cx.open_url(RELEASES_URL))
                .self_start(),
        )
        .child(render_update_row(cx))
        .child(SectionHeader::new("Keys"))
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
