//! `PoE` 2 weapon-set allocation selector on the tree toolbar
//! (`Allocate to: Both / Set 1 / Set 2`).

use gpui::{
    App, Context, Entity, IntoElement, ParentElement, Styled, Subscription, div, prelude::*, px,
};
use rubigo::{Select, SelectEvent, Theme};

use super::{compact_above_select, sync_select_labels};
use crate::tabs::tree::{TreeTab, TreeTabEvent};

/// Default number of weapon sets in `PoE` 2.
pub(crate) const DEFAULT_WEAPON_SET_COUNT: u32 = 2;
/// Maximum number of weapon sets supported in `PoE` 2 (including `AdditionalWeaponSet`).
const MAX_WEAPON_SET_COUNT: u32 = 3;

/// Clamps `mode` (`0` for Both/All, `1..=count` for a weapon set) to the available weapon sets.
#[must_use]
pub(crate) fn clamp_alloc_mode(mode: u32, weapon_set_count: u32) -> u32 {
    mode.min(weapon_set_count.clamp(DEFAULT_WEAPON_SET_COUNT, MAX_WEAPON_SET_COUNT))
}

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
        let selected = clamp_alloc_mode(mode, weapon_set_count) as usize;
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

impl TreeTab {
    /// Sets the allocation mode of the clicks: 0 for the main tree, else a weapon set.
    ///
    /// Node Power refreshes for the new mode at once, so no marks of the previous mode stay.
    pub fn set_alloc_mode(&mut self, mode: u32, cx: &mut Context<Self>) {
        let count = self.weapon_set_count(cx);
        let clamped = clamp_alloc_mode(mode, count);
        self.alloc_mode_select.sync(clamped, count, cx);
        if self.alloc_mode != clamped {
            self.alloc_mode = clamped;
            self.refresh_power(cx);
            self.refresh_overlay_marks();
            self.refresh_hover(cx);
            cx.notify();
        }
        if clamped != mode {
            cx.emit(TreeTabEvent::AllocModeChanged(clamped));
        }
    }

    pub(crate) fn on_alloc_mode_selected(&mut self, mode: u32, cx: &mut Context<Self>) {
        let mode = clamp_alloc_mode(mode, self.weapon_set_count(cx));
        if self.alloc_mode != mode {
            self.set_alloc_mode(mode, cx);
            cx.emit(TreeTabEvent::AllocModeChanged(mode));
        }
    }

    pub(crate) fn weapon_set_count(&self, cx: &App) -> u32 {
        self.shown_build(cx)
            .map_or(DEFAULT_WEAPON_SET_COUNT, |build| {
                build.sets.weapon_set_count
            })
    }

    /// Clamps `self.alloc_mode` to `weapon_set_count`, updates the selector, and emits
    /// [`TreeTabEvent::AllocModeChanged`] when the mode changes. Returns whether it changed.
    pub(crate) fn sync_alloc_mode(
        &mut self,
        weapon_set_count: u32,
        cx: &mut Context<Self>,
    ) -> bool {
        let clamped = clamp_alloc_mode(self.alloc_mode, weapon_set_count);
        let changed = self.alloc_mode != clamped;
        self.alloc_mode = clamped;
        self.alloc_mode_select
            .sync(self.alloc_mode, weapon_set_count, cx);
        if changed {
            cx.emit(TreeTabEvent::AllocModeChanged(clamped));
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::{alloc_mode_labels, clamp_alloc_mode};

    #[test]
    fn builds_labels_for_two_and_three_weapon_sets() {
        assert_eq!(alloc_mode_labels(2), ["Both", "Set 1", "Set 2"]);
        assert_eq!(alloc_mode_labels(3), ["All", "Set 1", "Set 2", "Set 3"]);
        assert_eq!(alloc_mode_labels(1), ["Both", "Set 1", "Set 2"]);
        assert_eq!(alloc_mode_labels(5), ["All", "Set 1", "Set 2", "Set 3"]);
    }

    #[test]
    fn clamps_mode_to_available_weapon_sets() {
        assert_eq!(clamp_alloc_mode(0, 2), 0);
        assert_eq!(clamp_alloc_mode(2, 2), 2);
        assert_eq!(clamp_alloc_mode(3, 2), 2);
        assert_eq!(clamp_alloc_mode(3, 3), 3);
        assert_eq!(clamp_alloc_mode(4, 3), 3);
        assert_eq!(clamp_alloc_mode(3, 1), 2);
    }
}
