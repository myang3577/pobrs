//! The keyboard focus of the rows: a focused row previews its passive like a hovered row, and
//! Enter or Space selects it like a click.

use gpui::{Context, Window};

use super::PowerReportState;

impl PowerReportState {
    /// Keeps a focus target for each shown row of a passive on the tree.
    pub(crate) fn sync_row_focus<V: 'static>(
        &mut self,
        access: fn(&mut V) -> &mut Self,
        on_hover: fn(&mut V, Option<u32>, &mut Context<V>),
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let ids: Vec<_> = self
            .shown_rows()
            .iter()
            .filter(|row| !row.cluster)
            .map(super::rows::PowerReportRow::id)
            .collect();
        self.row_focus
            .sync(ids, window, cx, move |view, row, focused, _, cx| {
                if focused {
                    on_hover(view, Some(row.node_id), cx);
                } else if access(view).hovered == Some(row.node_id) {
                    on_hover(view, None, cx);
                }
            });
    }
}

#[cfg(test)]
impl PowerReportState {
    /// The focus handle of the row of `node_id`.
    pub(crate) fn row_handle(&self, node_id: u32) -> Option<gpui::FocusHandle> {
        self.row_focus.handle(|row| row.node_id == node_id)
    }
}
