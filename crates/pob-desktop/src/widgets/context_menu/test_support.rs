//! Reads and runs the entries of a context menu in tests.

use gpui::VisualTestContext;
use rubigo::MenuItem;

/// The labels of `items`, with `|` for a divider.
#[must_use]
pub(crate) fn labels(items: &[MenuItem]) -> Vec<&str> {
    items
        .iter()
        .map(|item| item.label().unwrap_or("|"))
        .collect()
}

/// The entry of `items` with `label`.
///
/// # Errors
///
/// When `items` has no entry with `label`.
pub(crate) fn entry<'a>(items: &'a [MenuItem], label: &str) -> Result<&'a MenuItem, String> {
    items
        .iter()
        .find(|item| item.label() == Some(label))
        .ok_or_else(|| format!("no menu entry {label:?} in {:?}", labels(items)))
}

/// Runs the entry of `items` with `label`, as a click on it does, and lets the app settle.
///
/// # Errors
///
/// When `items` has no entry with `label`.
pub(crate) fn run(
    items: &[MenuItem],
    label: &str,
    cx: &mut VisualTestContext,
) -> Result<(), String> {
    let item = entry(items, label)?;
    cx.update(|window, cx| item.run(window, cx));
    cx.run_until_parked();
    Ok(())
}
