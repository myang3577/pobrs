//! The `PoE` 2 weapon set that gets the points of a click: both sets, or one of them.

use gpui::{App, Context, IntoElement};
use pob_build::WEAPON_SWAP_SETS;
use rubigo::Button;

use super::float::segments;
use crate::tabs::tree::{TreeTab, TreeTabEvent};

/// Clamps `mode` (`0` for Both/All, `1..=count` for a weapon set) to the available weapon sets.
#[must_use]
pub(crate) fn clamp_alloc_mode(mode: u32, weapon_set_count: u32) -> u32 {
    mode.min(weapon_set_count)
}

/// Labels of the allocation modes, by mode.
#[must_use]
pub(crate) fn alloc_mode_labels(weapon_set_count: u32) -> Vec<String> {
    let mut labels = Vec::with_capacity(weapon_set_count as usize + 1);
    labels.push(if weapon_set_count == 2 { "Both" } else { "All" }.to_owned());
    for set in 1..=weapon_set_count {
        labels.push(format!("Set {set}"));
    }
    labels
}

impl TreeTab {
    /// The buttons that set the allocation mode.
    pub(crate) fn render_alloc_mode(&self, cx: &Context<Self>) -> impl IntoElement {
        let labels = alloc_mode_labels(self.weapon_set_count(cx));
        let buttons = (0..).zip(labels).map(|(mode, label)| {
            Button::new(("tree-alloc-mode", mode), label)
                .pressed(self.alloc_mode == mode)
                .tooltip(if mode == 0 {
                    "New points count for every weapon set".to_owned()
                } else {
                    format!("New points count for weapon set {mode} only")
                })
                .on_click(cx.listener(move |tab, _, _, cx| tab.on_alloc_mode_selected(mode, cx)))
        });
        segments("tree-alloc-mode-selector", buttons, cx)
    }

    /// Sets the allocation mode of the clicks: 0 for the main tree, else a weapon set.
    ///
    /// Node Power refreshes for the new mode at once, so no marks of the previous mode stay.
    pub fn set_alloc_mode(&mut self, mode: u32, cx: &mut Context<Self>) {
        let count = self.weapon_set_count(cx);
        let clamped = clamp_alloc_mode(mode, count);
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
            .map_or(WEAPON_SWAP_SETS, |build| build.sets.weapon_set_count)
    }

    /// Clamps `self.alloc_mode` to `weapon_set_count`, and emits
    /// [`TreeTabEvent::AllocModeChanged`] when the mode changes. Returns whether it changed.
    pub(crate) fn sync_alloc_mode(
        &mut self,
        weapon_set_count: u32,
        cx: &mut Context<Self>,
    ) -> bool {
        let clamped = clamp_alloc_mode(self.alloc_mode, weapon_set_count);
        let changed = self.alloc_mode != clamped;
        self.alloc_mode = clamped;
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
    fn builds_labels_for_the_available_weapon_sets() {
        assert_eq!(alloc_mode_labels(2), ["Both", "Set 1", "Set 2"]);
        assert_eq!(alloc_mode_labels(3), ["All", "Set 1", "Set 2", "Set 3"]);
        assert_eq!(alloc_mode_labels(1), ["All", "Set 1"]);
    }

    #[test]
    fn clamps_mode_to_available_weapon_sets() {
        assert_eq!(clamp_alloc_mode(0, 2), 0);
        assert_eq!(clamp_alloc_mode(2, 2), 2);
        assert_eq!(clamp_alloc_mode(3, 2), 2);
        assert_eq!(clamp_alloc_mode(3, 3), 3);
        assert_eq!(clamp_alloc_mode(4, 3), 3);
        assert_eq!(clamp_alloc_mode(3, 1), 1);
    }
}
