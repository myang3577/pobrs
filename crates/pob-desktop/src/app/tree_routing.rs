//! Tree tab shortcuts, held modifiers, and dialogs at the shell level.
//!
//! GPUI sends key events and actions along the path of the focused element. The shell root is on
//! every path, so it sends the Tree tab shortcuts and modifier changes to the tab while the tab
//! is visible, also when the focus is in the header, the sidebar, or nowhere.

use gpui::{
    Action, AnyElement, App, Context, Div, Entity, KeyContext, KeyDownEvent, KeyUpEvent,
    ModifiersChangedEvent, Stateful, Window, prelude::*,
};

use super::DesktopApp;
use crate::actions::{SHELL_CONTEXT, in_text_control};
use crate::tabs::TabId;
use crate::tabs::compare::CompareTab;
use crate::tabs::items::ITEMS_TAB_CONTEXT;
use crate::tabs::skills::{PasteSkillGroup, SKILLS_TAB_CONTEXT, ToggleSkillDiffs};
use crate::tabs::tree::{TREE_TAB_CONTEXT, TreeTab};

type TreeHandler<A> = fn(&mut TreeTab, &A, &mut Window, &mut Context<TreeTab>);

impl DesktopApp {
    fn tree_visible(&self) -> bool {
        self.active_tab == Some(TabId::Tree)
    }

    fn skills_visible(&self) -> bool {
        self.active_tab == Some(TabId::Skills)
    }

    /// The key context of the shell root. It adds the active tab context while visible.
    pub(super) fn key_context(&self, cx: &App) -> KeyContext {
        let mut context = KeyContext::default();
        context.add(SHELL_CONTEXT);
        if self.tree_visible() {
            context.add(TREE_TAB_CONTEXT);
        } else if self.skills_visible() {
            context.add(SKILLS_TAB_CONTEXT);
        }
        if self.active_tab == Some(TabId::Configuration) {
            context.add(crate::tabs::config::CONFIG_CONTEXT);
        }
        if self.active_tab == Some(TabId::Compare)
            && self.compare_tab().read(cx).config_search(cx).is_some()
        {
            context.add(crate::tabs::compare::config::COMPARE_CONFIG_CONTEXT);
        }
        if self.active_tab == Some(TabId::Items) {
            context.add(ITEMS_TAB_CONTEXT);
        }
        if self.active_tab == Some(TabId::Calcs) {
            context.add(crate::actions::CALCS_CONTEXT);
        }
        context
    }

    /// The passive trees of the Compare tab, while it shows them.
    fn compare_trees(&self, cx: &App) -> Vec<Entity<TreeTab>> {
        if self.active_tab != Some(TabId::Compare) {
            return Vec::new();
        }
        self.compare.read(cx).shown_trees(cx)
    }

    /// The open Tree dialogs, for the shell modal layer.
    pub(super) fn tree_dialogs(&self, cx: &mut App) -> Vec<AnyElement> {
        if self.active_tab == Some(TabId::Compare) {
            return self.compare.update(cx, CompareTab::tree_dialogs);
        }
        if !self.tree_visible() {
            return Vec::new();
        }
        self.tree.update(cx, |tree, cx| tree.render_dialogs(cx))
    }

    /// Sends the held modifiers and keys to the trees of the Compare tab, as the Tree tab gets
    /// them, for the Shift trace and the attribute keys.
    fn route_compare_tree_events(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_modifiers_changed(cx.listener(|this, event: &ModifiersChangedEvent, _, cx| {
            for tree in this.compare_trees(cx) {
                tree.update(cx, |tree, cx| tree.update_modifiers(event.modifiers, cx));
            }
        }))
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            if this.has_open_modal(cx) || in_text_control(window) {
                return;
            }
            for tree in this.compare_trees(cx) {
                tree.update(cx, |tree, cx| tree.on_tab_key_down(event, window, cx));
            }
        }))
        .on_key_up(cx.listener(|this, event: &KeyUpEvent, window, cx| {
            for tree in this.compare_trees(cx) {
                tree.update(cx, |tree, cx| tree.on_tab_key_up(event, window, cx));
            }
        }))
    }

    /// Adds the Tree tab listeners to the shell root while the tab is visible.
    pub(super) fn route_tree_events(
        &self,
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if self.skills_visible() {
            return root
                .on_action(cx.listener(|this, _: &PasteSkillGroup, window, cx| {
                    if !this.has_open_modal(cx) && !in_text_control(window) {
                        this.skills.update(
                            cx,
                            super::super::tabs::skills::SkillsTab::paste_from_clipboard,
                        );
                    }
                }))
                .on_action(cx.listener(|this, _: &ToggleSkillDiffs, window, cx| {
                    if !this.has_open_modal(cx) && !in_text_control(window) {
                        this.skills
                            .update(cx, super::super::tabs::skills::SkillsTab::toggle_show_diffs);
                    }
                }));
        }
        if self.active_tab == Some(TabId::Compare) {
            return Self::route_compare_tree_events(root, cx);
        }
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

/// A shell listener that runs `handler` on the Tree tab when no dialog is open.
fn forward<A: Action>(
    handler: TreeHandler<A>,
    cx: &mut Context<DesktopApp>,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    forward_to(|app| &app.tree, handler, cx)
}
