//! The `PoE` 2 weapon set that gets the points of a click: both sets, or one of them.

use gpui::{App, Context, IntoElement, Styled};
use pob_build::{AllocationCounts, WEAPON_SWAP_SETS};
use rubigo::Button;

use super::points::is_over;
use super::segments::segments;
use crate::tabs::tree::{TreeTab, TreeTabEvent};
use crate::widgets::colors;

/// Clamps `mode` (`0` for Both/All, `1..=count` for a weapon set) to the available weapon sets.
#[must_use]
pub(crate) fn clamp_alloc_mode(mode: u32, weapon_set_count: u32) -> u32 {
    mode.min(weapon_set_count)
}

impl TreeTab {
    /// The buttons that choose the weapon sets of the new points, with the used points of each
    /// set.
    pub(crate) fn render_alloc_mode(
        &self,
        counts: &AllocationCounts,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let set_count = self.weapon_set_count(cx);
        let button = |mode: u32, label: String, tooltip: String| {
            Button::new(("tree-alloc-mode", mode), label)
                .pressed(self.alloc_mode == mode)
                .tooltip(tooltip)
                .on_click(cx.listener(move |tab, _, _, cx| tab.on_alloc_mode_selected(mode, cx)))
        };
        let all = button(
            0,
            if set_count == 2 {
                "Both sets"
            } else {
                "All sets"
            }
            .to_owned(),
            "New points count for every weapon set".to_owned(),
        );
        let used = counts.weapon_sets.as_ref();
        let sets = (1..=set_count).map(|set| {
            let index = usize::try_from(set - 1).unwrap_or_default();
            let points = used.and_then(|sets| Some((*sets.used.get(index)?, sets.max)));
            let label = points.map_or_else(
                || format!("Set {set}"),
                |(used, max)| format!("Set {set}, {used}/{max}"),
            );
            let is_over_max = points.is_some_and(|(used, max)| is_over(used, max as usize));
            let color = if is_over_max {
                colors::stat_negative()
            } else {
                colors::weapon_set_color(u8::try_from(set).unwrap_or(u8::MAX))
            };
            button(
                set,
                label,
                format!("New points count for weapon set {set} only"),
            )
            .text_color(color)
        });
        segments(
            "tree-alloc-mode-selector",
            [all].into_iter().chain(sets),
            cx,
        )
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
    use super::clamp_alloc_mode;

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
