//! The item pool: the items of the build that the loadout filter shows, which are those that no
//! slot uses at first, and the commands that sort and delete items.

mod menu;
mod render;

pub(super) use self::menu::copy_item_entry;
pub(super) use self::render::{ListRow, art_box, is_delete_key, list_notice, row_list};

use gpui::{App, Context, Modifiers, ScrollHandle};
use pob_session::views::items::BuildItemView;
use pob_session::views::items::pool::{
    DELETE_ALL_MESSAGE, NOT_EQUIPPED, delete_confirm_message, in_loadout, shown_loadout,
    socketed_ids, unused_item_ids,
};

use super::ItemsTab;
use super::confirm::ConfirmAction;
use super::drag::DraggedItem;
use super::hover::HoverPlace;

/// The state of the item pool.
pub(super) struct PoolState {
    /// The chosen loadout filter.
    choice: String,
    scroll: ScrollHandle,
}

impl Default for PoolState {
    fn default() -> Self {
        Self {
            choice: NOT_EQUIPPED.to_owned(),
            scroll: ScrollHandle::new(),
        }
    }
}

impl PoolState {
    /// Whether the user chose another filter than the items that no slot uses.
    fn is_filtered(&self) -> bool {
        self.choice != NOT_EQUIPPED
    }
}

impl ItemsTab {
    /// Drops a loadout filter that the build does not have.
    pub(super) fn sync_pool(&mut self, cx: &Context<Self>) {
        self.pool.choice = self.build(cx).map_or_else(
            || NOT_EQUIPPED.to_owned(),
            |build| shown_loadout(&build.sets, &self.pool.choice),
        );
    }

    /// Shows the items of the loadout filter `choice`.
    fn set_pool_filter(&mut self, choice: &str, cx: &mut Context<Self>) {
        choice.clone_into(&mut self.pool.choice);
        self.pool.scroll.set_offset(gpui::Point::default());
        cx.notify();
    }

    /// The items that the loadout filter shows.
    pub(super) fn visible_pool_items<'a>(&self, cx: &'a App) -> Vec<&'a BuildItemView> {
        let Some(build) = self.session.read(cx).build() else {
            return Vec::new();
        };
        let socketed = socketed_ids(&build.jewel_sockets);
        build
            .all_items
            .iter()
            .filter(|item| in_loadout(item, &build.sets, &self.pool.choice, &socketed))
            .collect()
    }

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

    fn unused_ids(&self, cx: &App) -> Vec<u32> {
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

    /// A click on a pool row: selects the item, and a Ctrl+click equips it or takes it off.
    fn click_pool_item(
        &mut self,
        item: &BuildItemView,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) {
        self.select_place(HoverPlace::Pool(item.id), cx);
        let ctrl = (modifiers.control || modifiers.platform) && !modifiers.alt;
        if !ctrl || !self.pool_can_edit(cx) {
            return;
        }
        let Some(slot) = self.equip_target(item, modifiers.shift, cx) else {
            return;
        };
        let equipped = item.equipped_slot.as_deref() == Some(slot.as_str());
        self.equip_slot(&slot, (!equipped).then_some(item.id), cx);
    }

    /// Moves pool item `id` before `before`.
    fn move_pool_item(&mut self, id: u32, before: u32, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.run_edit(move |session| session.move_item(id, Some(before)), cx);
        });
    }

    /// Adds an item dropped from the upgrades or the shared items to the pool.
    fn add_dropped_item(&mut self, dragged: &DraggedItem, cx: &mut Context<Self>) {
        match dragged {
            DraggedItem::Pool { .. } => {}
            DraggedItem::Catalog { item, .. } => self.add_to_build(item.raw.clone(), cx),
            DraggedItem::Shared { id, .. } => self.add_shared_to_build(*id, cx),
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
            DraggedItem::Shared { raw, .. } => self.equip_custom(slot, raw.clone(), cx),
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
