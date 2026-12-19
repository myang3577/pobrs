//! The item pool (upstream `ItemListControl`): the loadout filter, Sort, Del Unused, Del All,
//! and Delete, and the items of the build.

mod render;

pub(super) use self::render::{LIST_MAX_HEIGHT, list_row, list_section};

use gpui::{App, Context, FocusHandle, Modifiers, ScrollHandle, Subscription};
use pob_session::views::items::BuildItemView;
use pob_session::views::items::pool::{
    ANY_LOADOUT, delete_confirm_message, in_loadout, loadout_options, resolve_ctrl_click_slot,
    shown_loadout, socketed_ids, unused_item_ids,
};

use super::ItemsTab;
use super::choice::{self, Choice};
use super::confirm::ConfirmAction;
use super::hover::BoundsCell;

/// The state of the item pool.
pub(super) struct PoolState {
    loadout: Choice<String>,
    /// The chosen loadout filter.
    choice: String,
    selected: Option<u32>,
    pub(super) list_bounds: BoundsCell,
    pub(super) focus: FocusHandle,
    pub(super) scroll: ScrollHandle,
}

impl PoolState {
    pub(super) fn new(cx: &mut Context<ItemsTab>) -> (Self, Vec<Subscription>) {
        let (loadout, subscription) = Choice::new(
            choice::select("pool-loadout", "Filter item pool by loadout", cx),
            |tab: &ItemsTab| Some(&tab.pool.loadout),
            |tab, choice: String, cx| {
                tab.pool.choice = choice;
                tab.sync_pool(cx);
                cx.notify();
            },
            cx,
        );
        (
            Self {
                loadout,
                choice: ANY_LOADOUT.to_owned(),
                selected: None,
                list_bounds: BoundsCell::default(),
                focus: cx.focus_handle(),
                scroll: ScrollHandle::new(),
            },
            vec![subscription],
        )
    }

    pub(super) const fn clear_selection(&mut self) {
        self.selected = None;
    }
}

impl ItemsTab {
    /// Updates the loadout filter for the build.
    pub(super) fn sync_pool(&mut self, cx: &mut Context<Self>) {
        let Some(build) = self.build(cx) else {
            self.pool.loadout.set(Vec::new(), None, true, cx);
            return;
        };
        let shown = shown_loadout(&build.sets, &self.pool.choice);
        let options: Vec<(String, String)> = loadout_options(&build.sets)
            .into_iter()
            .map(|name| (name.clone(), name))
            .collect();
        let selected = build
            .all_items
            .iter()
            .any(|item| Some(item.id) == self.pool.selected);
        if !selected {
            self.pool.selected = None;
        }
        self.pool.choice.clone_from(&shown);
        self.pool.loadout.set(options, Some(&shown), false, cx);
    }

    /// The items that the loadout filter shows.
    fn visible_pool_items<'a>(&self, cx: &'a App) -> Vec<&'a BuildItemView> {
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

    fn selected_pool_item(&self, cx: &App) -> Option<BuildItemView> {
        let id = self.pool.selected?;
        self.visible_pool_items(cx)
            .into_iter()
            .find(|item| item.id == id)
            .cloned()
    }

    /// Deletes `item`, after a confirmation when an item set or the tree uses it.
    pub(super) fn request_delete(&mut self, item: &BuildItemView, cx: &mut Context<Self>) {
        let Some(build) = self.build(cx) else {
            return;
        };
        let game = build.game;
        match delete_confirm_message(item, game, &build.sets) {
            Some(message) => self.ask(
                "Delete Item",
                message,
                ConfirmAction::DeleteItems(vec![item.id]),
                cx,
            ),
            None => self.delete_items(vec![item.id], cx),
        }
    }

    /// Deletes the selected item of the pool.
    pub(super) fn delete_selected_pool_item(&mut self, cx: &mut Context<Self>) {
        if !self.pool_can_edit(cx) {
            return;
        }
        if let Some(item) = self.selected_pool_item(cx) {
            self.request_delete(&item, cx);
        }
    }

    fn request_delete_all(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<u32> = self
            .build(cx)
            .map_or_default(|build| build.all_items.iter().map(|item| item.id).collect());
        self.ask(
            "Delete All",
            "Are you sure you want to delete all items in this build?".to_owned(),
            ConfirmAction::DeleteItems(ids),
            cx,
        );
    }

    fn delete_unused(&mut self, cx: &mut Context<Self>) {
        let ids = self.build(cx).map_or_default(|build| {
            unused_item_ids(&build.all_items, &socketed_ids(&build.jewel_sockets))
        });
        self.delete_items(ids, cx);
    }

    /// Deletes the items `ids` in one edit.
    pub(super) fn delete_items(&mut self, ids: Vec<u32>, cx: &mut Context<Self>) {
        if ids.is_empty() {
            return;
        }
        if self.pool.selected.is_some_and(|id| ids.contains(&id)) {
            self.pool.selected = None;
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

    fn sort_pool(&mut self, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.run_edit(pob_session::BuildSession::sort_item_list, cx);
        });
    }

    /// A click on a pool row: selects it, and a Ctrl+click equips or takes off the item.
    fn click_pool_item(
        &mut self,
        item: &BuildItemView,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) {
        self.pool.selected = Some(item.id);
        cx.notify();
        let ctrl = (modifiers.control || modifiers.platform) && !modifiers.alt;
        if !ctrl || item.is_jewel || !self.pool_can_edit(cx) {
            return;
        }
        let weapon_set = self.build(cx).map_or(1, |build| build.sets.weapon_set);
        let target = resolve_ctrl_click_slot(
            item.compatible_slots.first().map(String::as_str),
            weapon_set,
            modifiers.shift,
            |slot| item.compatible_slots.iter().any(|entry| entry == slot),
        );
        let Some(slot) = target else {
            return;
        };
        if item.equipped_slot.as_deref() == Some(slot.as_str()) {
            self.equip_slot(&slot, None, cx);
        } else {
            self.equip_slot(&slot, Some(item.id), cx);
        }
    }

    /// Moves pool item `id` before `before`.
    fn move_pool_item(&mut self, id: u32, before: u32, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.run_edit(move |session| session.move_item(id, Some(before)), cx);
        });
    }
}
