//! Reads and chooses the entries of a context menu in the interaction tests.

use gpui::VisualTestContext;
use rubigo::MenuItem;

/// The labels of `items`, with `|` for a divider.
pub(crate) fn labels(items: &[MenuItem]) -> Vec<&str> {
    items
        .iter()
        .map(|item| item.label().unwrap_or("|"))
        .collect()
}

/// Runs the entry `label` of `items` as a click on it does. False when the menu has no such entry.
pub(crate) fn choose(items: &[MenuItem], label: &str, visual: &mut VisualTestContext) -> bool {
    let Some(item) = items.iter().find(|item| item.label() == Some(label)) else {
        return false;
    };
    visual.update(|window, cx| item.run(window, cx));
    visual.run_until_parked();
    true
}
