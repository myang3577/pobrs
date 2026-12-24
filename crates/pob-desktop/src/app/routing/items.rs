//! The commands and the dialogs of the Gear page at the shell level, so they work wherever the
//! focus is while the page shows.

use gpui::{Action, AnyElement, App, Context, Div, Stateful, Window, prelude::*};

use super::super::DesktopApp;
use super::tree::forward_to;
use crate::rail::ToolId;
use crate::tabs::TabId;
use crate::tabs::items::{
    CancelItemEdit, CraftItem, CreateItem, DeleteAllItems, DeleteUnusedItems, EditItemText,
    ItemsTab, ManageItemSets, SaveItem, SortItems, TradeForItems, TradeForSlot,
};

type ItemsHandler<A> = fn(&mut ItemsTab, &A, &mut Window, &mut Context<ItemsTab>);

impl DesktopApp {
    pub(super) fn items_visible(&self) -> bool {
        self.active_tool == ToolId::Builds
            && !self.is_builds_home_open()
            && self.active_tab == Some(TabId::Items)
    }

    /// The open dialogs of the Gear page, for the shell modal layer.
    pub(in crate::app) fn items_dialogs(&self, cx: &mut App) -> Vec<AnyElement> {
        if !self.items_visible() {
            return Vec::new();
        }
        self.items.update(cx, ItemsTab::render_dialogs)
    }

    /// Adds the actions of the Gear page to the shell root while the page is visible. The commands
    /// that need a build or an open item have a handler only while there is one.
    pub(in crate::app) fn route_items_events(
        &self,
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if !self.items_visible() {
            return root;
        }
        let root = root.on_action(forward(ItemsTab::open_hovered_item, cx));
        if self.session.read(cx).build().is_none() {
            return root;
        }
        let root = root
            .on_action(forward(
                |items, _: &TradeForItems, window, cx| items.open_trade_search(window, cx),
                cx,
            ))
            .on_action(forward(
                |items, _: &CraftItem, window, cx| items.open_craft(window, cx),
                cx,
            ))
            .on_action(forward(
                |items, _: &CreateItem, window, cx| items.open_create(window, cx),
                cx,
            ))
            .on_action(forward(
                |items, _: &ManageItemSets, _, cx| items.manage_item_sets(cx),
                cx,
            ))
            .on_action(forward(
                |items, _: &SortItems, _, cx| items.sort_pool(cx),
                cx,
            ))
            .on_action(forward(
                |items, _: &DeleteUnusedItems, _, cx| items.delete_unused(cx),
                cx,
            ))
            .on_action(forward(
                |items, _: &DeleteAllItems, _, cx| items.request_delete_all(cx),
                cx,
            ));
        if !self.items.read(cx).is_editing(cx) {
            return root.on_action(forward(
                |items, _: &TradeForSlot, window, cx| items.open_slot_trade_search(window, cx),
                cx,
            ));
        }
        root.on_action(forward(
            |items, _: &SaveItem, _, cx| items.save_display_item(cx),
            cx,
        ))
        .on_action(forward(
            |items, _: &CancelItemEdit, _, cx| items.close_display_item(cx),
            cx,
        ))
        .on_action(forward(
            |items, _: &EditItemText, window, cx| items.edit_display_text(window, cx),
            cx,
        ))
    }
}

/// A shell listener that runs `handler` on the Gear page when no dialog is open.
fn forward<A: Action>(
    handler: ItemsHandler<A>,
    cx: &mut Context<DesktopApp>,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    forward_to(|app| &app.items, handler, cx)
}
