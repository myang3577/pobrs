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
    ("Mod+N", "Open a new window with a blank build"),
    ("Mod+O", "Open the Builds home page"),
    ("Mod+1 to Mod+9", "Open a page of the build, or Atlas"),
    (
        "Mod+K",
        "Open the quick switcher (commands, tabs, windows, saved builds, and build sections)",
    ),
    (
        "Mod+S",
        "Save the current build (opens Save As if untitled)",
    ),
    ("Mod+Shift+S", "Save the build with a new name"),
    (
        "Mod+W",
        "Close the build (Ctrl+W) or window (Cmd+W on macOS), prompting to save changes",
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
        "Mod++, Mod+-, or Mod+0",
        "Make the text and the controls larger or smaller, or reset them",
    ),
    (
        "Mod+F",
        "Search the current view (Tree, Gear, Calcs, Config, or Builds)",
    ),
    (
        "Mod+C",
        "Copy the hovered or selected passive node, item, or socket group",
    ),
    (
        "Mod+V",
        "Paste an item or socket group (build codes and links open Import)",
    ),
    ("Mod+X", "Cut the selected build (on the Builds home page)"),
    ("Delete or Backspace", "Delete the selected entry"),
    ("F2", "Rename the selected entry"),
    ("Enter", "Open the selected build (on the Builds home page)"),
    ("Escape", "Close a dialog, menu, or popup, or clear search"),
    (
        "Shift+F10 or Menu",
        "Open the context menu for the focused item",
    ),
    (
        "Mouse wheel or PageUp/PageDown",
        "Zoom the passive tree (hold Shift to zoom faster)",
    ),
    ("E", "Edit the hovered item slot (Gear page)"),
    ("Ctrl+click", "Equip an item (Gear page)"),
    ("Mod+click", "Open a stat of the stats list in Calcs"),
    ("Double-click", "View or edit an item (Gear page)"),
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
        .child(SectionHeader::new("Keyboard Shortcuts"))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .text_size(px(14.))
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
                                        .text_size(px(13.))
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
