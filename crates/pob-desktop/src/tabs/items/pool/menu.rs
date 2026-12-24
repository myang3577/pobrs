//! The context menus of the items in the slots, the jewel sockets, the item pool, and the shared
//! items, and the menu of the item pool.

use gpui::{App, Context, IntoElement, SharedString, WeakEntity};
use pob_session::views::items::BuildItemView;
use pob_session::views::items::card::{ItemDisplay, ItemRarity};
use pob_session::views::items::pool::{loadout_options, resolve_ctrl_click_slot};
use rubigo::{ContextMenu, IconName, MenuItem};

use super::super::hover::HoverPlace;
use super::super::{ItemsTab, OpenInCraft};
use crate::widgets::context_menu::wiki::item_page;
use crate::widgets::context_menu::{
    copy_entry, ctrl_click_key, danger_entry, delete_key, duplicate_entry, item_wiki_entry,
    join_groups, object_menu, view_action, view_entry, wiki_entry,
};

impl ItemsTab {
    /// The menu of the item pool: Sort, Delete unused, Delete all, and the loadout filters.
    #[must_use]
    pub fn pool_menu(&self, cx: &Context<Self>) -> Vec<MenuItem> {
        let Some(build) = self.build(cx) else {
            return Vec::new();
        };
        let tab = cx.entity().downgrade();
        let can_edit = self.pool_can_edit(cx);
        let empty = build.all_items.is_empty();
        let filters = loadout_options(&build.sets).into_iter().map(|choice| {
            let checked = choice == self.pool.choice;
            view_action(choice.clone(), &tab, move |tab, _, cx| {
                tab.set_pool_filter(&choice, cx);
            })
            .checked(checked)
        });
        join_groups([
            vec![
                view_action("Sort", &tab, |tab, _, cx| tab.sort_pool(cx))
                    .disabled(!can_edit || empty),
                danger_entry("Delete unused", &tab, |tab, _, cx| tab.delete_unused(cx))
                    .disabled(!can_edit || self.unused_ids(cx).is_empty()),
                danger_entry("Delete all", &tab, |tab, _, cx| tab.request_delete_all(cx))
                    .disabled(!can_edit || empty),
            ],
            filters.collect(),
        ])
    }

    /// `el` with the menu of the item at `place`.
    pub(in super::super) fn with_item_menu(
        el: impl IntoElement,
        place: HoverPlace,
        cx: &Context<Self>,
    ) -> ContextMenu {
        let tab = cx.entity().downgrade();
        let id = SharedString::from(format!("item-menu-{place:?}"));
        object_menu(id, el, move |_, cx| {
            tab.update(cx, |tab, cx| tab.item_menu(&place, cx))
                .unwrap_or_default()
        })
    }

    /// The menu of the item at `place`. An empty slot or socket has no menu.
    #[must_use]
    pub fn item_menu(&self, place: &HoverPlace, cx: &Context<Self>) -> Vec<MenuItem> {
        match place {
            HoverPlace::Shared(id) => self.shared_item_menu(*id, cx),
            HoverPlace::Slot(_) | HoverPlace::Socket(_) | HoverPlace::Pool(_) => self
                .build_item_at(place, cx)
                .map_or_else(Vec::new, |item| self.build_item_menu(place, item, cx)),
        }
    }

    /// The build item at a slot, a socket, or a pool row.
    pub(in super::super) fn build_item_at<'a>(
        &self,
        place: &HoverPlace,
        cx: &'a App,
    ) -> Option<&'a BuildItemView> {
        let build = self.build(cx)?;
        let id = match place {
            HoverPlace::Slot(slot) => build.items.iter().find(|i| i.slot == *slot)?.id,
            HoverPlace::Socket(node) => {
                build
                    .jewel_sockets
                    .iter()
                    .find(|socket| socket.node_id == *node)?
                    .item_id?
            }
            HoverPlace::Pool(id) => *id,
            HoverPlace::Shared(_) => return None,
        };
        build.all_items.iter().find(|item| item.id == id)
    }

    fn build_item_menu(
        &self,
        place: &HoverPlace,
        item: &BuildItemView,
        cx: &Context<Self>,
    ) -> Vec<MenuItem> {
        let id = item.id;
        let tab = cx.entity().downgrade();
        let in_pool = matches!(place, HoverPlace::Pool(_));
        let edit = view_entry("Edit", IconName::SquarePen, &tab, move |tab, _, cx| {
            tab.open_build_item(id, cx);
        });
        // No crafting method changes a unique item.
        let unique = ItemDisplay::parse(&item.raw, None).rarity == ItemRarity::Unique;
        let craft = view_entry(
            "Open in Crafting",
            IconName::Hammer,
            &tab,
            move |_, _, cx| {
                cx.emit(OpenInCraft(id));
            },
        )
        .disabled(unique);
        let copy = copy_item_entry(&tab, &item.raw);
        let raw = item.raw.clone();
        let duplicate = duplicate_entry(&tab, move |tab, _, cx| {
            let raw = raw.clone();
            tab.session.update(cx, |session, cx| {
                session.run_edit(move |session| session.add_item(&raw), cx);
            });
        });
        let share = view_entry(
            "Add to shared items",
            IconName::PackagePlus,
            &tab,
            move |tab, _, cx| tab.share_item(id, cx),
        );
        let delete = danger_entry("Delete", &tab, move |tab, _, cx| {
            tab.delete_pool_item(id, cx);
        });
        let game = self.session.read(cx).active_game();
        let slot = match place {
            HoverPlace::Slot(slot) => Some(slot.clone()),
            HoverPlace::Pool(_) => item.equipped_slot.clone(),
            HoverPlace::Socket(_) | HoverPlace::Shared(_) => None,
        };
        let trade = self.search_trade_entry(&item.raw, slot, cx);
        join_groups([
            vec![
                if in_pool { edit } else { edit.shortcut("E") },
                craft,
                self.equip_entry(place, item, cx),
            ],
            vec![copy, duplicate, share, trade],
            vec![item_wiki_entry(game, item)],
            vec![if in_pool {
                delete.shortcut(delete_key())
            } else {
                delete
            }],
        ])
    }

    /// "Unequip" for an item in a slot or a socket, or a pool item in a slot, else "Equip" in the
    /// slot that a Ctrl+click picks.
    fn equip_entry(
        &self,
        place: &HoverPlace,
        item: &BuildItemView,
        cx: &Context<Self>,
    ) -> MenuItem {
        let tab = cx.entity().downgrade();
        let equipped = match place {
            HoverPlace::Socket(_) | HoverPlace::Slot(_) => Some(place.clone()),
            HoverPlace::Pool(_) | HoverPlace::Shared(_) => {
                item.equipped_slot.clone().map(HoverPlace::Slot)
            }
        };
        if let Some(equipped) = equipped {
            return view_entry("Unequip", IconName::CircleMinus, &tab, move |tab, _, cx| {
                tab.unequip(&equipped, cx);
            });
        }
        let target = self.equip_target(item, false, cx);
        let disabled = target.is_none();
        let id = item.id;
        let label = target
            .as_ref()
            .map_or_else(|| "Equip".to_owned(), |slot| format!("Equip in {slot}"));
        view_entry(label, IconName::Shirt, &tab, move |tab, _, cx| {
            if let Some(slot) = &target {
                tab.equip_slot(slot, Some(id), cx);
            }
        })
        .shortcut(ctrl_click_key())
        .disabled(disabled)
    }

    /// The slot that a Ctrl+click (with Shift for the other weapon set) on pool item `item` uses.
    pub(in super::super) fn equip_target(
        &self,
        item: &BuildItemView,
        shift: bool,
        cx: &Context<Self>,
    ) -> Option<String> {
        if item.is_jewel {
            return None;
        }
        let weapon_set = self.build(cx).map_or(1, |build| build.sets.weapon_set);
        resolve_ctrl_click_slot(
            item.compatible_slots.first().map(String::as_str),
            weapon_set,
            shift,
            |slot| item.compatible_slots.iter().any(|entry| entry == slot),
        )
    }

    fn shared_item_menu(&self, id: u32, cx: &Context<Self>) -> Vec<MenuItem> {
        let Some(raw) = self.shared_raw(id).map(str::to_owned) else {
            return Vec::new();
        };
        let tab = cx.entity().downgrade();
        let can_add = self.build(cx).is_some();
        let edit_raw = raw.clone();
        let edit = view_entry("Edit", IconName::SquarePen, &tab, move |tab, _, cx| {
            tab.open_item_text(edit_raw.clone(), cx);
        });
        let add = view_entry("Add to build", IconName::Plus, &tab, move |tab, _, cx| {
            tab.add_shared_to_build(id, cx);
        });
        let copy = copy_item_entry(&tab, &raw);
        let delete = danger_entry("Delete", &tab, move |tab, _, cx| {
            tab.request_remove_shared(id, cx);
        });
        let game = self.session.read(cx).active_game();
        let display = ItemDisplay::parse(&raw, None);
        let base = display.base_type.unwrap_or(display.name);
        let trade = self.search_trade_entry(&raw, None, cx);
        join_groups([
            vec![edit.disabled(!can_add), add.disabled(!can_add)],
            vec![copy, trade],
            vec![wiki_entry(game, item_page(&raw, &base))],
            vec![delete.shortcut(delete_key())],
        ])
    }
}

/// "Copy" of the item text `raw`.
pub(in super::super) fn copy_item_entry(tab: &WeakEntity<ItemsTab>, raw: &str) -> MenuItem {
    let raw = raw.to_owned();
    copy_entry(tab, move |tab, _, cx| tab.copy_text(raw.clone(), cx))
}
