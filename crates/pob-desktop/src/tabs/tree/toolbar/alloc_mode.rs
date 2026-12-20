//! `PoE` 2 weapon-set allocation selector on the tree toolbar
//! (`Allocate to: Both / Set 1 / Set 2`).

use gpui::{
    App, Context, Entity, IntoElement, ParentElement, Styled, Subscription, div, prelude::*, px,
};
use rubigo::{Select, SelectEvent, Theme};

use super::{compact_above_select, sync_select_labels};

/// Default number of weapon sets in `PoE` 2.
pub(crate) const DEFAULT_WEAPON_SET_COUNT: u32 = 2;
/// Maximum number of weapon sets supported in `PoE` 2 (including `AdditionalWeaponSet`).
const MAX_WEAPON_SET_COUNT: u32 = 3;

/// Option labels for the weapon-set allocation selector.
#[must_use]
pub(crate) fn alloc_mode_labels(weapon_set_count: u32) -> Vec<String> {
    let count = weapon_set_count.clamp(DEFAULT_WEAPON_SET_COUNT, MAX_WEAPON_SET_COUNT);
    let mut labels = Vec::with_capacity(count as usize + 1);
    labels.push(if count == 3 { "All" } else { "Both" }.to_owned());
    for set in 1..=count {
        labels.push(format!("Set {set}"));
    }
    labels
}

/// State of the `PoE` 2 `Allocate to:` weapon-set selector on the tree toolbar.
pub(crate) struct AllocModeSelectState {
    select: Entity<Select>,
    last_labels: Vec<String>,
    _subscription: Subscription,
}

impl AllocModeSelectState {
    /// Creates the weapon-set selector with `on_change` invoked when the user chooses a mode.
    pub(crate) fn new<V: 'static>(
        on_change: fn(&mut V, u32, &mut Context<V>),
        cx: &mut Context<V>,
    ) -> Self {
        let select = compact_above_select("tree-alloc-mode-select", "Allocate to", cx);
        let subscription = cx.subscribe(&select, move |view, _, event, cx| {
            if let SelectEvent::Change(index) = *event {
                let mode = u32::try_from(index).unwrap_or(0);
                on_change(view, mode, cx);
            }
        });
        let mut state = Self {
            select,
            last_labels: Vec::new(),
            _subscription: subscription,
        };
        state.sync(0, DEFAULT_WEAPON_SET_COUNT, cx);
        state
    }

    /// Synchronizes available weapon-set entries and selected mode (`0` for Both/All, `1..=3` for
    /// a weapon set).
    pub(crate) fn sync(&mut self, mode: u32, weapon_set_count: u32, cx: &mut App) {
        let labels = alloc_mode_labels(weapon_set_count);
        let selected = (mode as usize).min(labels.len().saturating_sub(1));
        sync_select_labels(
            &self.select,
            &mut self.last_labels,
            labels,
            Some(selected),
            cx,
        );
    }

    /// Renders `Allocate to:` and the compact select control.
    pub(crate) fn render(&self, cx: &App) -> impl IntoElement {
        let theme = Theme::get(cx);
        div()
            .debug_selector(|| "tree-alloc-mode-selector".to_owned())
            .flex()
            .items_center()
            .gap(px(5.))
            .child(
                div()
                    .text_size(theme.text.compact)
                    .text_color(theme.colors.text)
                    .child("Allocate to:"),
            )
            .child(div().min_w(px(72.)).child(self.select.clone()))
    }

    #[cfg(test)]
    pub(crate) fn select(&self) -> Entity<Select> {
        self.select.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::alloc_mode_labels;

    #[test]
    fn builds_labels_for_two_and_three_weapon_sets() {
        assert_eq!(alloc_mode_labels(2), ["Both", "Set 1", "Set 2"]);
        assert_eq!(alloc_mode_labels(3), ["All", "Set 1", "Set 2", "Set 3"]);
        assert_eq!(alloc_mode_labels(1), ["Both", "Set 1", "Set 2"]);
        assert_eq!(alloc_mode_labels(5), ["All", "Set 1", "Set 2", "Set 3"]);
    }
}
