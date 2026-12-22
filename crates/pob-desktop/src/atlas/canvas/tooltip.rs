//! The tooltip of the hovered Atlas node: its name and stats in the in-game frame, the options of
//! a choice node, and the points of the previewed path.

use gpui::{AnyElement, Context, Window};

use super::AtlasTreeCanvas;
use crate::tabs::tree::overlay::tooltip::{LockedTreeTooltip, render_locked_or_live};
use crate::widgets::keywords::LockStep;
use crate::widgets::passive_tooltip::columns::tooltip_max_height;
use crate::widgets::passive_tooltip::{HeaderSlices, PassiveTooltip};

/// A view lower than this many pixels does not limit the tooltip height.
const MIN_LIMITING_HEIGHT: f64 = 100.0;

impl AtlasTreeCanvas {
    /// Synchronizes the Atlas tooltip's Alt-lock with `window` and reconciles any deferred
    /// pointer event once the lock releases. Returns whether the tooltip is locked.
    pub(super) fn sync_tooltip_lock(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        if self.pointer.is_panning() {
            self.tooltip_lock.clear();
            self.pointer.deferred_move = None;
            return false;
        }
        match self.tooltip_lock.step(window, cx) {
            LockStep::Capture => {
                let current = self.current_tooltip();
                self.tooltip_lock.capture(current, cx)
            }
            LockStep::Locked => true,
            LockStep::Unlocked => {
                self.apply_deferred_move(window, cx);
                false
            }
            LockStep::Idle => false,
        }
    }

    /// The tooltip of the hovered node, unless the pointer pans the tree.
    pub(super) fn render_tooltip(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.pointer.is_panning() {
            self.tooltip_lock.clear();
            self.pointer.deferred_move = None;
            return None;
        }
        let locked = self.sync_tooltip_lock(window, cx);
        let blocked = !locked && self.tooltip_lock.blocked_by_other(window, cx);
        render_locked_or_live(
            locked.then(|| self.tooltip_lock.locked()).flatten(),
            blocked,
            || self.current_tooltip(),
        )
    }

    fn current_tooltip(&self) -> Option<LockedTreeTooltip> {
        let hover = self.pointer.hover.as_ref()?;
        let chosen = self.marks.choices.get(&hover.node).copied();
        let node = self.data.node_view(hover.node, chosen)?;
        let manifest = self.data.manifest.clone();
        let header = manifest
            .as_deref()
            .and_then(|manifest| HeaderSlices::of(manifest, &node, false));
        let max_height = (self.view.size.height > MIN_LIMITING_HEIGHT).then(|| {
            #[expect(clippy::cast_possible_truncation, reason = "view height fits f32")]
            tooltip_max_height(self.view.size.height as f32)
        });
        let tooltip = PassiveTooltip::new(node)
            .header(header)
            .manifest(manifest)
            .path_length(hover.path_length)
            .max_height(max_height);
        Some(LockedTreeTooltip {
            pointer: hover.window_position,
            tooltip,
        })
    }
}
