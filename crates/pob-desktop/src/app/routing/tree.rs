//! Tree tab modifiers and dialogs, and the key context of the shell root.
//!
//! GPUI sends key events and actions along the path of the focused element. The shell root is on
//! every path, so it sends the modifier changes to the visible trees, also when the focus is in
//! the header, the sidebar, or nowhere.

use gpui::{
    Action, AnyElement, App, Context, Div, Entity, KeyContext, ModifiersChangedEvent, Stateful,
    Window, prelude::*,
};

use super::super::DesktopApp;
use crate::actions::SHELL_CONTEXT;
use crate::rail::ToolId;
use crate::tabs::TabId;
use crate::tabs::compare::CompareTab;
use crate::tabs::items::ITEMS_TAB_CONTEXT;
use crate::tabs::tree::TreeTab;

impl DesktopApp {
    fn tree_visible(&self) -> bool {
        self.active_tool == ToolId::Builds
            && !self.is_builds_home_open()
            && self.active_tab == Some(TabId::Tree)
    }

    /// The key context of the shell root. It adds the Items tab context while that tab shows.
    pub(in crate::app) fn key_context(&self) -> KeyContext {
        let mut context = KeyContext::default();
        context.add(SHELL_CONTEXT);
        if self.items_visible() {
            context.add(ITEMS_TAB_CONTEXT);
        }
        context
    }

    /// The passive trees of the Compare tab, while it shows them.
    fn compare_trees(&self, cx: &App) -> Vec<Entity<TreeTab>> {
        if self.active_tool != ToolId::Builds
            || self.is_builds_home_open()
            || self.active_tab != Some(TabId::Compare)
        {
            return Vec::new();
        }
        self.compare.read(cx).shown_trees(cx)
    }

    /// The open Tree dialogs, for the shell modal layer.
    pub(in crate::app) fn tree_dialogs(&self, cx: &mut App) -> Vec<AnyElement> {
        if self.active_tool != ToolId::Builds || self.is_builds_home_open() {
            return Vec::new();
        }
        if self.active_tab == Some(TabId::Compare) {
            return self.compare.update(cx, CompareTab::tree_dialogs);
        }
        if !self.tree_visible() {
            return Vec::new();
        }
        self.tree.update(cx, |tree, cx| tree.render_dialogs(cx))
    }

    /// Sends the held modifiers to the visible trees, for the Shift trace and the Ctrl clicks.
    pub(in crate::app) fn route_tree_events(
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        root.on_modifiers_changed(cx.listener(|this, event: &ModifiersChangedEvent, _, cx| {
            let trees = if this.tree_visible() {
                vec![this.tree.clone()]
            } else {
                this.compare_trees(cx)
            };
            for tree in trees {
                tree.update(cx, |tree, cx| tree.update_modifiers(event.modifiers, cx));
            }
        }))
    }
}

/// A shell listener that runs `handler` on the tab that `tab` finds when no dialog is open.
pub(super) fn forward_to<T: 'static, A: Action>(
    tab: fn(&DesktopApp) -> &Entity<T>,
    handler: fn(&mut T, &A, &mut Window, &mut Context<T>),
    cx: &mut Context<DesktopApp>,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    cx.listener(move |this, action: &A, window, cx| {
        if this.has_open_modal(cx) {
            return;
        }
        tab(this)
            .clone()
            .update(cx, |view, cx| handler(view, action, window, cx));
    })
}
