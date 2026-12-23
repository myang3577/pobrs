//! The tooltip of the hovered Atlas node: its name and stats in the in-game frame, the options of
//! a choice node, and the points of the previewed path.

use gpui::{Context, Window};

use super::AtlasTreeCanvas;
use crate::tabs::tree::overlay::tooltip::{LockState, LockedTreeTooltip, NodeTooltip};
use crate::widgets::passive_tooltip::columns::tooltip_max_height;
use crate::widgets::passive_tooltip::{HeaderSlices, PassiveTooltip};

/// A view lower than this many pixels does not limit the tooltip height.
const MIN_LIMITING_HEIGHT: f64 = 100.0;

impl NodeTooltip for AtlasTreeCanvas {
    fn lock_state(&mut self) -> LockState<'_> {
        (&mut self.tooltip_lock, &mut self.pointer.deferred_move)
    }

    fn hides_tooltip(&self) -> bool {
        self.pointer.is_panning()
    }

    fn apply_deferred_move(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.follow_deferred_move(window, cx);
    }

    fn hovered_tooltip(&mut self, _: &mut Context<Self>) -> Option<LockedTreeTooltip> {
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
