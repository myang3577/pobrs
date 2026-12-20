//! Keyboard actions and bindings of the Tree tab: canvas pan/zoom/reset, search focus and
//! stepping, spec stepping, power toggle, stat diff toggle (`Ctrl+D`), hovered node copy
//! (`Ctrl+C`), and the held `PoE` 2 attribute keys.

use gpui::{
    App, ClipboardItem, Context, Focusable, KeyBinding, KeyDownEvent, KeyUpEvent, Window, actions,
};
use pob_tree_model::search::MatchStep;

use super::node_copy::format_node_copy;
use crate::tabs::tree::TreeTab;
use crate::tabs::tree::view::PAN_STEP;

/// Key context of the focused tree canvas.
pub const TREE_CONTEXT: &str = "TreeCanvas";
/// Key context that the shell root adds while the Tree tab is visible.
pub const TREE_TAB_CONTEXT: &str = "TreeTab";
/// Key context of the search input wrapper.
pub const SEARCH_CONTEXT: &str = "TreeSearch";

/// Context of the Tree tab shortcuts. The shell root has [`TREE_TAB_CONTEXT`] while the Tree tab
/// is visible, so the shortcuts work wherever the focus is, except in text controls and dialogs,
/// where Up and Down move in the lists.
const TAB_NON_TEXT: &str = "TreeTab && !TextControl && !Modal";

/// The keyboard and mouse help of the passive tree canvas for assistive technology.
pub(crate) const TREE_KEY_HELP: &str = "Left/Right pan, Up/Down switch the tree, +/- or \
PageUp/PageDown zoom, Ctrl-click zooms in and Ctrl-right-click out, 0 resets view, / or Ctrl+F \
searches, Ctrl+M manages trees, P toggles power, Hold Shift to trace a path, Ctrl+C copies hovered \
node, Esc clears";

actions!(
    tree,
    [
        /// Zoom the tree in one step about the view center.
        ZoomIn,
        /// Zoom the tree out one step about the view center.
        ZoomOut,
        /// Fit the whole tree in the view.
        ResetView,
        /// Move the tree left.
        PanLeft,
        /// Move the tree right.
        PanRight,
        /// Clear search, pickers, popover, power focus, and hover.
        ClearPointer,
        /// Focus the passive tree search input.
        FocusSearch,
        /// Step to the previous search match (`Shift+Enter`).
        SearchPrev,
        /// Toggle the node power heatmap (`P`).
        TogglePower,
        /// Activate the previous tree spec (`Up`).
        PrevSpec,
        /// Activate the next tree spec (`Down`).
        NextSpec,
        /// Copy the hovered passive node's text (`Ctrl/Cmd+C`).
        CopyNode,
        /// Open the `Manage Passive Trees` dialog (`Ctrl+M`; `Cmd+M` minimizes on macOS).
        ManageTrees,
    ]
);

/// Binds all keyboard shortcuts of the Tree tab.
pub fn bind_keys(cx: &mut App) {
    let canvas = Some(TREE_CONTEXT);
    let tab_non_text = Some(TAB_NON_TEXT);
    let search = Some(SEARCH_CONTEXT);

    cx.bind_keys([
        KeyBinding::new("+", ZoomIn, canvas),
        KeyBinding::new("shift-=", ZoomIn, canvas),
        KeyBinding::new("=", ZoomIn, canvas),
        KeyBinding::new("pageup", ZoomIn, canvas),
        KeyBinding::new("-", ZoomOut, canvas),
        KeyBinding::new("pagedown", ZoomOut, canvas),
        KeyBinding::new("0", ResetView, canvas),
        KeyBinding::new("left", PanLeft, canvas),
        KeyBinding::new("right", PanRight, canvas),
        KeyBinding::new("/", FocusSearch, canvas),
        KeyBinding::new("escape", ClearPointer, canvas),
        KeyBinding::new("shift-enter", SearchPrev, search),
        KeyBinding::new("p", TogglePower, tab_non_text),
        KeyBinding::new("shift-p", TogglePower, tab_non_text),
        KeyBinding::new("up", PrevSpec, tab_non_text),
        KeyBinding::new("down", NextSpec, tab_non_text),
        KeyBinding::new("ctrl-f", FocusSearch, tab_non_text),
        KeyBinding::new("ctrl-c", CopyNode, tab_non_text),
        KeyBinding::new("ctrl-m", ManageTrees, tab_non_text),
    ]);

    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("cmd-f", FocusSearch, tab_non_text),
            KeyBinding::new("cmd-c", CopyNode, tab_non_text),
        ]);
    }
}

impl TreeTab {
    pub(crate) fn zoom_in(&mut self, _: &ZoomIn, _: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        self.view.zoom_in();
        self.on_camera_changed(cx);
        self.set_hover(None, cx);
    }

    pub(crate) fn zoom_out(&mut self, _: &ZoomOut, _: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        self.view.zoom_out();
        self.on_camera_changed(cx);
        self.set_hover(None, cx);
    }

    pub(crate) fn reset_view(&mut self, _: &ResetView, _: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        self.view.reset();
        self.on_camera_changed(cx);
        self.set_hover(None, cx);
    }

    pub(crate) fn pan_left(&mut self, _: &PanLeft, _: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        self.view.pan(PAN_STEP, 0.0);
        self.on_camera_changed(cx);
        self.set_hover(None, cx);
    }

    pub(crate) fn pan_right(&mut self, _: &PanRight, _: &mut Window, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        self.view.pan(-PAN_STEP, 0.0);
        self.on_camera_changed(cx);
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
        self.set_hover(None, cx);
        cx.notify();
    }

    pub(crate) fn focus_search(
        &mut self,
        _: &FocusSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal() {
            return;
        }
        let handle = self.search_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
    }

    pub(crate) fn center_on_node(&mut self, node_id: u32, cx: &mut Context<Self>) {
        if let Some(tree) = &self.tree
            && let Some(node) = tree.build.graph.node(node_id)
        {
            self.view.center_on(node.position);
            self.on_camera_changed(cx);
        }
        self.refresh_overlay_marks();
        cx.notify();
    }

    pub(crate) fn step_search(&mut self, step: MatchStep, cx: &mut Context<Self>) {
        let Some(node_id) = self.search.step(step) else {
            return;
        };
        self.center_on_node(node_id, cx);
    }

    pub(crate) fn toggle_power_key(
        &mut self,
        _: &TogglePower,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal() || crate::key_repeat::is_repeat(cx) {
            return;
        }
        let next = !self.power.shown();
        self.set_power_shown(next, cx);
    }

    pub(crate) fn prev_spec(&mut self, _: &PrevSpec, _: &mut Window, cx: &mut Context<Self>) {
        self.step_spec(-1, cx);
    }

    pub(crate) fn next_spec(&mut self, _: &NextSpec, _: &mut Window, cx: &mut Context<Self>) {
        self.step_spec(1, cx);
    }

    pub(crate) fn step_spec(&mut self, delta: i32, cx: &mut Context<Self>) {
        if self.has_open_modal() {
            return;
        }
        let next = {
            let session = self.session.read(cx);
            let Some(build) = session.build() else {
                return;
            };
            let candidate = build.sets.active_spec.checked_add_signed(delta);
            candidate.filter(|id| build.sets.tree_specs.iter().any(|s| s.id == *id))
        };
        if let Some(spec_id) = next {
            self.session.update(cx, |session, cx| {
                session.run_edit(move |session| session.set_active_spec(spec_id), cx);
            });
        }
    }

    pub(crate) fn copy_hovered_node(
        &mut self,
        _: &CopyNode,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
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

    /// Shows or hides the stat changes of the node previews (Ctrl/Cmd+D).
    pub(crate) fn toggle_show_diffs(&mut self, cx: &mut Context<Self>) {
        self.diff.toggle_show_diffs(&self.session, cx);
        self.refresh_hover(cx);
        cx.notify();
    }

    pub(crate) fn manage_trees_key(
        &mut self,
        _: &ManageTrees,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal() {
            return;
        }
        self.open_spec_manager(cx);
    }
}

/// The `PoE` 2 attribute keys that the user holds while the Tree tab shows.
impl TreeTab {
    pub(crate) fn on_tab_key_down(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
        let mods = event.keystroke.modifiers;
        if self.has_open_modal() || mods.control || mods.platform || mods.alt {
            return;
        }
        self.choices
            .held_attributes
            .set_key(&event.keystroke.key.to_ascii_lowercase(), true);
    }

    pub(crate) fn on_tab_key_up(
        &mut self,
        event: &KeyUpEvent,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
        self.choices
            .held_attributes
            .set_key(&event.keystroke.key.to_ascii_lowercase(), false);
    }
}
