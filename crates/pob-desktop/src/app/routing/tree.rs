//! Tree tab modifiers, tools, and dialogs, the panel of the atlas tree, and the key context of the
//! shell root.
//!
//! GPUI sends key events and actions along the path of the focused element. The shell root is on
//! every path, so it sends the modifier changes to the visible trees, also when the focus is in
//! the header, the sidebar, or nowhere.

use gpui::{
    Action, AnyElement, App, Context, Div, Entity, Focusable, KeyContext, ModifiersChangedEvent,
    Stateful, Window, prelude::*,
};

use pob_core::Game;
use pob_session::{BuildSession, SessionError};

use super::super::DesktopApp;
use crate::actions::SHELL_CONTEXT;
use crate::atlas::{ToggleAtlasPanel, panel};
use crate::rail::ToolId;
use crate::tabs::TabId;
use crate::tabs::compare::CompareTab;
use crate::tabs::items::ITEMS_TAB_CONTEXT;
use crate::tabs::tree::TreeTab;

impl DesktopApp {
    fn tree_visible(&self) -> bool {
        self.active_tool() == Some(ToolId::Builds)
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
        if self.active_tool() != Some(ToolId::Builds)
            || self.is_builds_home_open()
            || self.active_tab != Some(TabId::Compare)
        {
            return Vec::new();
        }
        self.compare.read(cx).shown_trees(cx)
    }

    /// Closes the popups on the nodes of the shown trees, when the page changes.
    pub(in crate::app) fn close_node_popups(&self, cx: &mut App) {
        for tree in self.compare_trees(cx) {
            tree.update(cx, TreeTab::dismiss_popups);
        }
        self.tree.update(cx, TreeTab::dismiss_popups);
        self.atlas_workspace()
            .update(cx, |atlas, cx| atlas.set_choice_target(None, cx));
    }

    /// The open Tree dialogs, for the shell modal layer.
    pub(in crate::app) fn tree_dialogs(&self, cx: &mut App) -> Vec<AnyElement> {
        if self.active_tool() != Some(ToolId::Builds) || self.is_builds_home_open() {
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

    /// Adds the actions of the tree tools to the shell root while a tree shows, so that they work
    /// before the tree has the focus.
    fn route_tree_tools(&self, root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let shows_atlas = self.active_tool() == Some(ToolId::Atlas) && !self.atlas.is_home_open();
        if shows_atlas {
            return root.on_action(cx.listener(Self::toggle_atlas_panel));
        }
        let session = self.session.read(cx);
        if !self.tree_visible() || session.build().is_none() || !self.tree.read(cx).has_tree() {
            return root;
        }
        let is_poe1 = session.active_game() == Game::Poe1;
        root.on_action(forward(TreeTab::toggle_node_power, cx))
            .on_action(forward(TreeTab::compare_trees, cx))
            .on_action(forward(TreeTab::manage_trees, cx))
            .on_action(forward(TreeTab::reset_tree, cx))
            .when(is_poe1, |root| {
                root.on_action(forward(TreeTab::find_timeless_jewel, cx))
            })
    }

    fn toggle_atlas_panel(
        &mut self,
        _: &ToggleAtlasPanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_open_modal(cx) {
            return;
        }
        let open = !panel::is_open(cx);
        self.set_atlas_panel(open, cx);
        // The focus can be in the closed panel.
        if !open {
            let target = self
                .atlas
                .workspace
                .read(cx)
                .canvas()
                .map_or_else(|| self.default_focus_handle(cx), |c| c.focus_handle(cx));
            window.focus(&target, cx);
        }
    }

    /// Opens or closes the panel of the atlas tree and remembers it for the next launch.
    pub(in crate::app) fn set_atlas_panel(&self, open: bool, cx: &mut Context<Self>) {
        if panel::is_open(cx) == open {
            return;
        }
        panel::set_open(open, cx);
        self.remember(move |session| session.remember_atlas_panel_open(open), cx);
    }

    /// Writes a setting for the next launch in the background and shows a failure as an error.
    pub(in crate::app) fn remember(
        &self,
        write: impl FnOnce(&BuildSession) -> Result<(), SessionError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let written = self.session.read(cx).query(write, cx);
        let session = self.session.clone();
        cx.spawn(async move |_, cx| {
            if let Err(err) = written.await {
                session.update(cx, |session, cx| session.set_error(err.to_string(), cx));
            }
        })
        .detach();
    }

    /// Sends the held modifiers to the visible trees, for the Shift trace and the Ctrl clicks.
    pub(in crate::app) fn route_tree_events(
        &self,
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let root = self.route_tree_tools(root, cx);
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

/// A shell listener that runs `handler` on the Tree tab when no dialog is open.
fn forward<A: Action>(
    handler: fn(&mut TreeTab, &A, &mut Window, &mut Context<TreeTab>),
    cx: &mut Context<DesktopApp>,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    forward_to(|app| &app.tree, handler, cx)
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
