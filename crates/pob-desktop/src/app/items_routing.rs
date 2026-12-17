//! Items tab shortcuts and dialogs at the shell level, so they work wherever the focus is while
//! the tab shows.

use gpui::{Action, AnyElement, App, Context, Div, Stateful, Window, prelude::*};

use super::DesktopApp;
use super::tree_routing::forward_to;
use crate::tabs::TabId;
use crate::tabs::items::ItemsTab;

type ItemsHandler<A> = fn(&mut ItemsTab, &A, &mut Window, &mut Context<ItemsTab>);

impl DesktopApp {
    fn items_visible(&self) -> bool {
        self.active_tab == Some(TabId::Items)
    }

    /// The open Items dialogs, for the shell modal layer.
    pub(super) fn items_dialogs(&self, cx: &mut App) -> Vec<AnyElement> {
        if !self.items_visible() {
            return Vec::new();
        }
        self.items.update(cx, ItemsTab::render_dialogs)
    }

    /// Adds the Items tab actions to the shell root while the tab is visible.
    pub(super) fn route_items_events(
        &self,
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if !self.items_visible() {
            return root;
        }
        root.on_action(forward(ItemsTab::copy_item, cx))
            .on_action(forward(ItemsTab::paste_item, cx))
            .on_action(forward(ItemsTab::open_hovered_item, cx))
            .on_action(forward(ItemsTab::toggle_item_diffs, cx))
            .on_action(forward(ItemsTab::find_in_database, cx))
    }
}

/// A shell listener that runs `handler` on the Items tab when no dialog is open.
fn forward<A: Action>(
    handler: ItemsHandler<A>,
    cx: &mut Context<DesktopApp>,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    forward_to(|app| &app.items, handler, cx)
}
