//! Keyboard actions and bindings of the focused tree canvas: pan, zoom, reset, and clear. The
//! shell sends Mod+F (search) and Mod+C (copy the hovered node) to the Tree tab.

use gpui::{App, ClipboardItem, Context, KeyBinding, Window, actions};
use pob_tree_model::search::MatchStep;

use super::node_copy::format_node_copy;
use crate::tabs::tree::TreeTab;
use crate::tabs::tree::canvas::view::{PAN_STEP, SHIFT_ZOOM_STEPS};

/// Key context of the focused tree canvas.
pub const TREE_CONTEXT: &str = "TreeCanvas";
/// Key context of the panel at the right of the tree.
pub(crate) const PANEL_CONTEXT: &str = "TreePanel";
/// Key context of the search input wrapper.
pub const SEARCH_CONTEXT: &str = "TreeSearch";

/// The keyboard and mouse help of the passive tree canvas for assistive technology.
pub(crate) const TREE_KEY_HELP: &str = if cfg!(target_os = "macos") {
    "Left/Right pan, +/- or PageUp/PageDown zoom, Ctrl-click zooms in and Ctrl-right-click out, \
0 resets view, Cmd+F searches, Hold Shift to trace a path, Cmd+C copies hovered node, Esc clears"
} else {
    "Left/Right pan, +/- or PageUp/PageDown zoom, Ctrl-click zooms in and Ctrl-right-click out, \
0 resets view, Ctrl+F searches, Hold Shift to trace a path, Ctrl+C copies hovered node, Esc clears"
};

actions!(
    tree,
    [
        /// Zoom in on the passive tree.
        ZoomIn,
        /// Zoom in faster on the passive tree (`Shift+PageUp`).
        ZoomInFast,
        /// Zoom out on the passive tree.
        ZoomOut,
        /// Zoom out faster on the passive tree (`Shift+PageDown`).
        ZoomOutFast,
        /// Fit the entire passive tree in view.
        ResetView,
        /// Pan the passive tree left.
        PanLeft,
        /// Pan the passive tree right.
        PanRight,
        /// Clear search, pickers, popover, selected row, and hover.
        ClearPointer,
        /// Step to the previous search match (`Shift+Enter`).
        SearchPrev,
        /// Show or hide the panel at the right of the tree.
        ToggleTreePanel,
        /// Find the passives that add the most to one stat of the build.
        FindBestPassives,
        /// Show or hide the gain of each passive as a heat map on the tree.
        ToggleNodePower,
        /// Show or hide the differences from another tree of the build.
        CompareTrees,
        /// Add, rename, sort, import, or delete the trees of the build.
        ManageTrees,
        /// Reset the passive tree or remove all tattoos.
        ResetTree,
        /// Find the timeless jewels that add the most to a socket.
        FindTimelessJewel,
    ]
);

/// Binds the keys of the tree canvas and its search.
pub fn bind_keys(cx: &mut App) {
    let canvas = Some(TREE_CONTEXT);
    let search = Some(SEARCH_CONTEXT);

    cx.bind_keys([
        KeyBinding::new("+", ZoomIn, canvas),
        KeyBinding::new("shift-=", ZoomIn, canvas),
        KeyBinding::new("=", ZoomIn, canvas),
        KeyBinding::new("pageup", ZoomIn, canvas),
        KeyBinding::new("shift-pageup", ZoomInFast, canvas),
        KeyBinding::new("-", ZoomOut, canvas),
        KeyBinding::new("pagedown", ZoomOut, canvas),
        KeyBinding::new("shift-pagedown", ZoomOutFast, canvas),
        KeyBinding::new("0", ResetView, canvas),
        KeyBinding::new("left", PanLeft, canvas),
        KeyBinding::new("right", PanRight, canvas),
        KeyBinding::new("escape", ClearPointer, canvas),
        KeyBinding::new("escape", ClearPointer, Some(PANEL_CONTEXT)),
        KeyBinding::new("shift-enter", SearchPrev, search),
    ]);
}

impl TreeTab {
    pub(crate) fn zoom_in(&mut self, _: &ZoomIn, _: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        self.view.zoom_in();
        self.on_camera_changed(cx);
        self.tooltip_lock.clear();
        self.pointer.deferred_move = None;
        self.set_hover(None, cx);
    }

    pub(crate) fn zoom_in_fast(&mut self, _: &ZoomInFast, _: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        self.view.zoom_steps(SHIFT_ZOOM_STEPS);
        self.on_camera_changed(cx);
        self.tooltip_lock.clear();
        self.pointer.deferred_move = None;
        self.set_hover(None, cx);
    }

    pub(crate) fn zoom_out(&mut self, _: &ZoomOut, _: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        self.view.zoom_out();
        self.on_camera_changed(cx);
        self.tooltip_lock.clear();
        self.pointer.deferred_move = None;
        self.set_hover(None, cx);
    }

    pub(crate) fn zoom_out_fast(
        &mut self,
        _: &ZoomOutFast,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal() {
            return;
        }
        self.view.zoom_steps(-SHIFT_ZOOM_STEPS);
        self.on_camera_changed(cx);
        self.tooltip_lock.clear();
        self.pointer.deferred_move = None;
        self.set_hover(None, cx);
    }

    pub(crate) fn reset_view(&mut self, _: &ResetView, _: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        self.view.reset();
        self.on_camera_changed(cx);
        self.tooltip_lock.clear();
        self.pointer.deferred_move = None;
        self.set_hover(None, cx);
    }

    pub(crate) fn pan_left(&mut self, _: &PanLeft, _: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        self.view.pan(PAN_STEP, 0.0);
        self.on_camera_changed(cx);
        self.tooltip_lock.clear();
        self.pointer.deferred_move = None;
        self.set_hover(None, cx);
    }

    pub(crate) fn pan_right(&mut self, _: &PanRight, _: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        self.view.pan(-PAN_STEP, 0.0);
        self.on_camera_changed(cx);
        self.tooltip_lock.clear();
        self.pointer.deferred_move = None;
        self.set_hover(None, cx);
    }

    pub(crate) fn clear_pointer(
        &mut self,
        _: &ClearPointer,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal() {
            return;
        }
        if self.search.clear() {
            self.search_input
                .update(cx, |input, cx| input.set_text("", cx));
            self.save_search(String::new(), cx);
        }
        self.choices.close_all();
        self.socket_popover.close();
        self.power_report.clear_focus();
        self.refresh_overlay_marks();
        self.tooltip_lock.clear();
        self.pointer.deferred_move = None;
        self.set_hover(None, cx);
        cx.notify();
    }

    /// Centers the tree on `node_id`. The next frame centers it again: before the tree draws, it
    /// has no camera to move, and a new build restores its saved camera there.
    pub(crate) fn center_on_node(&mut self, node_id: u32, cx: &mut Context<Self>) {
        if let Some(tree) = &self.tree
            && let Some(node) = tree.build.graph.node(node_id)
        {
            self.view.center_on(node.position);
            self.on_camera_changed(cx);
        }
        self.pending_center = Some(node_id);
        self.refresh_overlay_marks();
        cx.notify();
    }

    /// Focuses `node_id` as upstream `PassiveTreeView:Focus` (zoom level 12, search set to the
    /// node ID). Defers camera placement until the tree and viewport are ready.
    pub fn focus_node(&mut self, node_id: u32, cx: &mut Context<Self>) {
        if self.tree.is_some() && !self.view.size.is_empty() {
            self.pending_focus = None;
            self.apply_focus_node(node_id, cx);
        } else {
            self.pending_focus = Some(node_id);
            cx.notify();
        }
    }

    pub(crate) fn apply_focus_node(&mut self, node_id: u32, cx: &mut Context<Self>) {
        let query = node_id.to_string();
        let focused = if let Some(tree) = &self.tree {
            let focused = if let Some(node) = tree.build.graph.node(node_id) {
                self.view.focus_on(node.position, &tree.build.graph);
                true
            } else {
                false
            };
            self.search.set_query(query.clone(), Some(&tree.build));
            focused
        } else {
            self.search.set_query(query.clone(), None);
            false
        };
        if focused {
            self.on_camera_changed(cx);
        }
        let input = self.search_input.clone();
        let text = query.clone();
        cx.defer(move |cx| {
            input.update(cx, |field, cx| field.set_text(text, cx));
        });
        self.save_search(query, cx);
        self.refresh_overlay_marks();
        cx.notify();
    }

    /// Centers the node of [`Self::center_on_node`] once the view has a camera.
    pub(crate) fn apply_pending_center(&mut self, cx: &mut Context<Self>) {
        if self.view.camera().is_none() {
            return;
        }
        let Some(node_id) = self.pending_center.take() else {
            return;
        };
        if let Some(tree) = &self.tree
            && let Some(node) = tree.build.graph.node(node_id)
        {
            self.view.center_on(node.position);
            self.on_camera_changed(cx);
        }
    }

    pub(crate) fn step_search(&mut self, step: MatchStep, cx: &mut Context<Self>) {
        let Some(node_id) = self.search.step(step) else {
            return;
        };
        self.center_on_node(node_id, cx);
    }

    /// Copies the text of the hovered node (Mod+C).
    pub(crate) fn copy_hovered_node(&mut self, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        let Some(text) = self.hovered_copy_text(cx) else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }

    pub(crate) fn hovered_copy_text(&self, cx: &App) -> Option<String> {
        let tree = self.tree.as_ref()?;
        let hover = self.pointer.hover.as_ref()?;
        let (node, replaced) = tree.build.effective_node(&tree.data, hover.node)?;
        let build = self.shown_build(cx);
        let mastery_effect = build
            .and_then(|b| b.mastery_effects.get(&node.id))
            .and_then(|id| node.mastery_effects.iter().find(|e| e.id == *id));
        let timeless = tree.build.marks.annotations.timeless.get(&node.id);
        format_node_copy(tree.data.game, &node, replaced, mastery_effect, timeless)
    }
}
