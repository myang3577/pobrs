//! The primary selection of Linux: the text that the user selected last, which a middle click
//! pastes into a text field.

use gpui::App;

/// Whether the platform has a primary selection.
pub(super) const SUPPORTED: bool = cfg!(any(target_os = "linux", target_os = "freebsd"));

/// The text of the primary selection.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub(super) fn read(cx: &App) -> Option<String> {
    cx.read_from_primary().and_then(|item| item.text())
}

/// The text of the primary selection.
#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
pub(super) const fn read(_: &App) -> Option<String> {
    None
}

/// Makes `text` the primary selection.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub(super) fn write(text: &str, cx: &App) {
    cx.write_to_primary(gpui::ClipboardItem::new_string(text.to_owned()));
}

/// Makes `text` the primary selection.
#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
pub(super) const fn write(_: &str, _: &App) {}
