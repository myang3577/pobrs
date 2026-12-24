//! The commands for the items of the build: delete, sort, and equip.

mod menu;

pub(super) use self::menu::copy_item_entry;

use gpui::{App, Context, KeyDownEvent};
use pob_session::views::items::BuildItemView;
use pob_session::views::items::pool::{
    DELETE_ALL_MESSAGE, delete_confirm_message, socketed_ids, unused_item_ids,
};

use super::ItemsTab;
use super::confirm::ConfirmAction;
use super::drag::DraggedItem;

/// Whether `event` is the Delete or Backspace key with no modifier, which deletes the focused row.
pub(super) fn is_delete_key(event: &KeyDownEvent) -> bool {
    let keystroke = &event.keystroke;
    matches!(keystroke.key.as_str(), "delete" | "backspace") && !keystroke.modifiers.modified()
}

impl ItemsTab {
    /// Whether a pool command can run: a build is open and no build edit waits.
    pub(super) fn pool_can_edit(&self, cx: &App) -> bool {
        self.build(cx).is_some() && !self.session.read(cx).has_pending_edits()
    }

    /// Deletes `item`, after a confirmation when an item set or the tree uses it.
    pub(super) fn request_delete(&mut self, item: &BuildItemView, cx: &mut Context<Self>) {
        let Some(build) = self.build(cx) else {
            return;
        };
        let game = build.game;
        match delete_confirm_message(item, game, &build.sets) {
            Some(message) => self.ask(
                "Delete item",
                message,
                ConfirmAction::DeleteItems(vec![item.id]),
                cx,
            ),
            None => self.delete_items(vec![item.id], cx),
        }
    }

    /// Deletes build item `id`, as [`Self::request_delete`] does.
    pub(super) fn delete_pool_item(&mut self, id: u32, cx: &mut Context<Self>) {
        if !self.pool_can_edit(cx) {
            return;
        }
        let item = self
            .build(cx)
            .and_then(|build| build.all_items.iter().find(|item| item.id == id))
            .cloned();
        if let Some(item) = item {
            self.request_delete(&item, cx);
        }
    }

    /// Asks to delete every item of the build.
    pub(crate) fn request_delete_all(&mut self, cx: &mut Context<Self>) {
        if !self.pool_can_edit(cx) {
            return;
        }
        let ids: Vec<u32> = self
            .build(cx)
            .map_or_default(|build| build.all_items.iter().map(|item| item.id).collect());
        if !ids.is_empty() {
            self.ask(
                "Delete all items",
                DELETE_ALL_MESSAGE.to_owned(),
                ConfirmAction::DeleteItems(ids),
                cx,
            );
        }
    }

    /// Deletes the items that no item set and no passive tree uses.
    pub(crate) fn delete_unused(&mut self, cx: &mut Context<Self>) {
        if self.pool_can_edit(cx) {
            let ids = self.unused_ids(cx);
            self.delete_items(ids, cx);
        }
    }

    /// The IDs of the items that no item set and no passive tree uses.
    pub(super) fn unused_ids(&self, cx: &App) -> Vec<u32> {
        self.build(cx).map_or_default(|build| {
            unused_item_ids(&build.all_items, &socketed_ids(&build.jewel_sockets))
        })
    }

    /// Deletes the items `ids` in one edit.
    pub(super) fn delete_items(&mut self, ids: Vec<u32>, cx: &mut Context<Self>) {
        if ids.is_empty() {
            return;
        }
        self.session.update(cx, |session, cx| {
            if let [id] = ids.as_slice() {
                let id = *id;
                session.run_edit(move |session| session.delete_item(id), cx);
            } else {
                session.run_edit(move |session| session.delete_items(&ids), cx);
            }
        });
    }

    /// Sorts the items of the build.
    pub(crate) fn sort_pool(&mut self, cx: &mut Context<Self>) {
        if self.pool_can_edit(cx) {
            self.session.update(cx, |session, cx| {
                session.run_edit(pob_session::BuildSession::sort_item_list, cx);
            });
        }
    }

    /// Equips an item dropped on `slot`.
    pub(super) fn drop_on_slot(
        &mut self,
        slot: &str,
        dragged: &DraggedItem,
        cx: &mut Context<Self>,
    ) {
        match dragged {
            DraggedItem::Pool { id, .. } => self.equip_slot(slot, Some(*id), cx),
            DraggedItem::Catalog { item, .. } => self.equip_custom(slot, item.raw.clone(), cx),
            DraggedItem::Shared { raw, .. } | DraggedItem::Trade { raw, .. } => {
                self.equip_custom(slot, raw.clone(), cx);
            }
        }
    }

    /// Adds item text to the build.
    pub(super) fn add_to_build(&mut self, raw: String, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.run_edit(move |session| session.add_item(&raw), cx);
        });
    }

    /// Adds item text to the build and equips it in `slot`.
    pub(super) fn equip_custom(&mut self, slot: &str, raw: String, cx: &mut Context<Self>) {
        let slot = slot.to_owned();
        self.session.update(cx, |session, cx| {
            session.run_edit(move |session| session.equip_custom_item(&slot, &raw), cx);
        });
    }
}
