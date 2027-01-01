//! Keyboard actions and bindings of the focused tree canvas: pan, zoom, reset, and clear. The
//! shell sends Mod+F (search) and Mod+C (copy the hovered node) to the Tree tab.

use gpui::{
    App, ClipboardItem, Context, Div, KeyBinding, Role, Stateful, Window, actions, prelude::*,
};
use pob_tree_model::search::MatchStep;

use super::node_copy::format_node_copy;
use crate::tabs::tree::TreeTab;
use crate::tabs::tree::canvas::view::{PAN_STEP, SHIFT_ZOOM_STEPS};

/// A tree canvas navigation or clear command from keyboard shortcuts.
#[derive(Debug, Clone, Copy)]
pub(crate) enum StageCommand {
    /// Zoom about the view center by this many steps (positive in, negative out).
    ZoomSteps(i32),
    /// Fit the whole tree in view.
    ResetView,
    /// Pan horizontally by this many view pixels.
    Pan(f64),
    /// Clear active search, pickers, and hover.
    ClearPointer,
}

/// Attaches the `TreeCanvas` key context, ARIA canvas role, and navigation/clear handlers to
/// `stage`.
pub(crate) fn attach_stage_keys<V: 'static>(
    stage: Stateful<Div>,
    aria_label: &'static str,
    handle: fn(&mut V, StageCommand, &mut Window, &mut Context<V>),
    cx: &Context<V>,
) -> Stateful<Div> {
    stage
        .key_context(TREE_CONTEXT)
        .role(Role::Canvas)
        .aria_label(aria_label)
        .aria_description(TREE_KEY_HELP)
        .on_action(
            cx.listener(move |v, _: &ZoomIn, w, cx| handle(v, StageCommand::ZoomSteps(1), w, cx)),
        )
        .on_action(cx.listener(move |v, _: &ZoomInFast, w, cx| {
            handle(v, StageCommand::ZoomSteps(SHIFT_ZOOM_STEPS), w, cx);
        }))
        .on_action(
            cx.listener(move |v, _: &ZoomOut, w, cx| handle(v, StageCommand::ZoomSteps(-1), w, cx)),
        )
        .on_action(cx.listener(move |v, _: &ZoomOutFast, w, cx| {
            handle(v, StageCommand::ZoomSteps(-SHIFT_ZOOM_STEPS), w, cx);
        }))
        .on_action(
            cx.listener(move |v, _: &ResetView, w, cx| handle(v, StageCommand::ResetView, w, cx)),
        )
        .on_action(
            cx.listener(move |v, _: &PanLeft, w, cx| handle(v, StageCommand::Pan(PAN_STEP), w, cx)),
        )
        .on_action(cx.listener(move |v, _: &PanRight, w, cx| {
            handle(v, StageCommand::Pan(-PAN_STEP), w, cx);
        }))
        .on_action(cx.listener(move |v, _: &ClearPointer, w, cx| {
            handle(v, StageCommand::ClearPointer, w, cx);
        }))
}

/// Key context of the focused tree canvas.
pub const TREE_CONTEXT: &str = "TreeCanvas";
/// Key context of the node power panel at the right of the tree.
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
        /// Show or hide what each passive adds to the build.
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
    pub(crate) fn handle_stage_command(
        &mut self,
        command: StageCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal() {
            return;
        }
        match command {
            StageCommand::ZoomSteps(steps) => self.view.zoom_steps(steps),
            StageCommand::ResetView => self.view.reset(),
            StageCommand::Pan(dx) => self.view.pan(dx, 0.0),
            StageCommand::ClearPointer => {
                self.clear_pointer(&ClearPointer, window, cx);
                return;
            }
        }
        self.on_camera_changed(cx);
        self.tooltip_lock.clear();
        self.pointer.deferred_move = None;
        self.set_hover(None, cx);
    }

    pub(crate) fn reset_view(
        &mut self,
        _: &ResetView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.handle_stage_command(StageCommand::ResetView, window, cx);
    }

    /// Closes what is open on the tree. A key that closes nothing goes on to the window.
    pub(crate) fn clear_pointer(
        &mut self,
        _: &ClearPointer,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal() {
            return;
        }
        if self.dismiss_popups(cx) {
            return;
        }
        let had_search = self.search.clear();
        if had_search {
            self.search_input
                .update(cx, |input, cx| input.set_text("", cx));
            self.save_search(String::new(), cx);
        }
        let cleared = self.choices.close_all()
            | self.power_report.clear_focus()
            | self.tooltip_lock.is_locked()
            | had_search;
        if !cleared {
            cx.propagate();
        }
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
    /// node ID). The next frame places the camera, after it places the camera of a new build.
    pub fn focus_node(&mut self, node_id: u32, cx: &mut Context<Self>) {
        self.pending_focus = Some(node_id);
        cx.notify();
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
