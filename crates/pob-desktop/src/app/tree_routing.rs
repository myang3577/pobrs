//! Tree tab shortcuts, held modifiers, and dialogs at the shell level.
//!
//! GPUI sends key events and actions along the path of the focused element. The shell root is on
//! every path, so it sends the Tree tab shortcuts and modifier changes to the tab while the tab
//! is visible, also when the focus is in the header, the sidebar, or nowhere.

use gpui::{
    Action, AnyElement, App, Context, Div, KeyContext, KeyDownEvent, KeyUpEvent,
    ModifiersChangedEvent, Stateful, Window, prelude::*,
};

use super::DesktopApp;
use crate::actions::SHELL_CONTEXT;
use crate::tabs::TabId;
use crate::tabs::tree::{TREE_TAB_CONTEXT, TreeTab};

/// The key context of every rubigo text control. Their keys stay text editing.
const TEXT_CONTROL_CONTEXT: &str = "TextControl";

type TreeHandler<A> = fn(&mut TreeTab, &A, &mut Window, &mut Context<TreeTab>);

impl DesktopApp {
    fn tree_visible(&self) -> bool {
        self.active_tab == Some(TabId::Tree)
    }

    /// The key context of the shell root. It adds [`TREE_TAB_CONTEXT`] while the Tree tab is
    /// visible.
    pub(super) fn key_context(&self) -> KeyContext {
        let mut context = KeyContext::default();
        context.add(SHELL_CONTEXT);
        if self.tree_visible() {
            context.add(TREE_TAB_CONTEXT);
        }
        context
    }

    /// The open Tree dialogs, for the shell modal layer.
    pub(super) fn tree_dialogs(&self, cx: &mut App) -> Vec<AnyElement> {
        if !self.tree_visible() {
            return Vec::new();
        }
        self.tree.update(cx, |tree, cx| tree.render_dialogs(cx))
    }

    /// Adds the Tree tab listeners to the shell root while the tab is visible.
    pub(super) fn route_tree_events(
        &self,
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if !self.tree_visible() {
            return root;
        }
        root.on_modifiers_changed(cx.listener(|this, event: &ModifiersChangedEvent, _, cx| {
            this.tree
                .update(cx, |tree, cx| tree.update_modifiers(event.modifiers, cx));
        }))
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            if this.has_open_modal(cx) || in_text_control(window) {
                return;
            }
            this.tree
                .update(cx, |tree, cx| tree.on_tab_key_down(event, window, cx));
        }))
        .on_key_up(cx.listener(|this, event: &KeyUpEvent, window, cx| {
            this.tree
                .update(cx, |tree, cx| tree.on_tab_key_up(event, window, cx));
        }))
        .on_action(forward(TreeTab::focus_search, cx))
        .on_action(forward(TreeTab::toggle_power_key, cx))
        .on_action(forward(TreeTab::prev_spec, cx))
        .on_action(forward(TreeTab::next_spec, cx))
        .on_action(forward(TreeTab::copy_hovered_node, cx))
        .on_action(forward(TreeTab::toggle_diffs_key, cx))
        .on_action(forward(TreeTab::manage_trees_key, cx))
    }
}

/// A shell listener that runs `handler` on the Tree tab when no dialog is open.
fn forward<A: Action>(
    handler: TreeHandler<A>,
    cx: &mut Context<DesktopApp>,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    cx.listener(move |this, action: &A, window, cx| {
        if this.has_open_modal(cx) {
            return;
        }
        this.tree
            .update(cx, |tree, cx| handler(tree, action, window, cx));
    })
}

fn in_text_control(window: &Window) -> bool {
    window
        .context_stack()
        .iter()
        .any(|context| context.contains(TEXT_CONTROL_CONTEXT))
}
