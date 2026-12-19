//! The keyboard focus of the Power Report rows: a focused row previews its node like a hovered
//! row, and Enter or Space focuses the node like a click.

use gpui::{Context, Window};
use pob_build::NodePowerResult;
use pob_session::views::tree::nodes::TreeNodeView;
use rustc_hash::FxHashMap;

use super::PowerReportState;

impl PowerReportState {
    /// Keeps a focus target for each row of a node of `nodes` in `result`, or none without a
    /// result.
    pub(crate) fn sync_row_focus<V: 'static>(
        &mut self,
        result: Option<(&NodePowerResult, &FxHashMap<u32, TreeNodeView>)>,
        access: fn(&mut V) -> &mut Self,
        on_hover: impl Fn(&mut V, Option<u32>, &mut Context<V>) + Clone + 'static,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let ids: Vec<u32> = result.map_or_default(|(result, nodes)| {
            result
                .entries
                .iter()
                .map(|entry| entry.node_id)
                .filter(|id| nodes.contains_key(id))
                .collect()
        });
        self.row_focus
            .sync(ids, window, cx, move |view, &node_id, focused, _, cx| {
                if focused {
                    on_hover(view, Some(node_id), cx);
                } else if access(view).hovered == Some(node_id) {
                    on_hover(view, None, cx);
                }
            });
    }
}

#[cfg(test)]
impl PowerReportState {
    /// The focus handle of the row of `node_id`.
    pub(crate) fn row_handle(&self, node_id: u32) -> Option<gpui::FocusHandle> {
        self.row_focus.handle(|id| *id == node_id)
    }
}
