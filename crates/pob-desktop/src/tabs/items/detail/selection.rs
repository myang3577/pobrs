//! The selected slot, jewel socket, or item of a list, which the right panel shows with its
//! upgrades.

use gpui::{App, Context};
use pob_build::trade::TradeSlot;
use pob_session::views::items::slots::weapon_slot_set;

use super::super::ItemsTab;
use super::super::hover::HoverPlace;
use super::super::upgrades::UpgradePlace;

/// The first weapon slot of weapon set `set`.
const fn first_weapon(set: u32) -> &'static str {
    match set {
        2 => "Weapon 1 Swap",
        3 => "Weapon 1 Set 3",
        _ => "Weapon 1",
    }
}

/// The weapon slot of weapon set `set` at the side of the weapon slot `slot`.
fn weapon_of_set(slot: &str, set: u32) -> String {
    let first = first_weapon(set);
    if slot.starts_with("Weapon 2") {
        first.replacen('1', "2", 1)
    } else {
        first.to_owned()
    }
}

impl ItemsTab {
    /// Selects `place`. An item of a list that a slot or a socket holds selects its place.
    pub(in super::super) fn select_place(&mut self, place: HoverPlace, cx: &mut Context<Self>) {
        let place = match place {
            HoverPlace::Pool(id) => self.place_of_item(id, cx).unwrap_or(place),
            _ => place,
        };
        if self.selection != place {
            self.selection = place;
            self.scroll_detail_to_top(cx);
        }
        self.apply_selection(cx);
    }

    /// Selects the first weapon slot of the active weapon set.
    pub(in super::super) fn select_first_slot(&mut self, cx: &mut Context<Self>) {
        let set = self.build(cx).map_or(1, |build| build.sets.weapon_set);
        self.select_place(HoverPlace::Slot(first_weapon(set).to_owned()), cx);
    }

    /// The slot or the socket of the active sets that holds build item `id`.
    fn place_of_item(&self, id: u32, cx: &App) -> Option<HoverPlace> {
        let build = self.build(cx)?;
        self.equipment.places().find(|place| match place {
            HoverPlace::Slot(slot) => build
                .items
                .iter()
                .any(|item| item.id == id && item.slot == *slot),
            HoverPlace::Socket(node) => build
                .jewel_sockets
                .iter()
                .any(|socket| socket.node_id == *node && socket.item_id == Some(id)),
            HoverPlace::Pool(_) | HoverPlace::Shared(_) => false,
        })
    }

    /// Keeps the selection on a place that the build has: a weapon slot moves to the active
    /// weapon set, and a list item that a slot took moves to the slot.
    pub(in super::super) fn sync_selection(&mut self, cx: &mut Context<Self>) {
        let set = self.build(cx).map_or(1, |build| build.sets.weapon_set);
        let place = match &self.selection {
            HoverPlace::Slot(slot) if weapon_slot_set(slot).is_some() => {
                Some(HoverPlace::Slot(weapon_of_set(slot, set)))
            }
            HoverPlace::Pool(id) => {
                let known = self
                    .build(cx)
                    .is_some_and(|build| build.all_items.iter().any(|item| item.id == *id));
                known.then(|| self.place_of_item(*id, cx).unwrap_or(HoverPlace::Pool(*id)))
            }
            HoverPlace::Shared(id) => self
                .shared_entry(*id)
                .is_some()
                .then_some(HoverPlace::Shared(*id)),
            place => self
                .equipment
                .places()
                .any(|known| known == *place)
                .then(|| place.clone()),
        };
        self.selection = place.unwrap_or_else(|| HoverPlace::Slot(first_weapon(set).to_owned()));
        self.apply_selection(cx);
    }

    /// The slot or the socket that the upgrades are for: the selected one, or where the selected
    /// item would go.
    pub(in super::super) fn selected_slot(&self, cx: &Context<Self>) -> Option<TradeSlot> {
        match &self.selection {
            HoverPlace::Slot(slot) => Some(TradeSlot::Slot(slot.clone())),
            HoverPlace::Socket(node) => Some(TradeSlot::Socket(*node)),
            HoverPlace::Pool(id) => {
                let item = self
                    .build(cx)?
                    .all_items
                    .iter()
                    .find(|item| item.id == *id)?;
                self.default_place(item.is_jewel, &item.compatible_slots, |tab| {
                    tab.equip_target(item, false, cx)
                })
            }
            HoverPlace::Shared(id) => {
                let entry = self.shared_entry(*id)?;
                let jewel = pob_build::is_jewel_text(&entry.item.raw);
                self.default_place(jewel, &entry.slots, |_| entry.slots.first().cloned())
            }
        }
    }

    /// Where an item with the slots `slots` goes: a jewel in the first jewel socket of the tree,
    /// and another item in the slot of `equip`.
    fn default_place(
        &self,
        jewel: bool,
        slots: &[String],
        equip: impl Fn(&Self) -> Option<String>,
    ) -> Option<TradeSlot> {
        if jewel {
            let socket = self.equipment.sockets.first();
            return socket
                .map(|socket| TradeSlot::Socket(socket.node_id))
                .or_else(|| slots.first().cloned().map(TradeSlot::Slot));
        }
        equip(self).map(TradeSlot::Slot)
    }

    /// The name of `slot` in the page.
    pub(in super::super) fn slot_name(&self, slot: &TradeSlot) -> String {
        match slot {
            TradeSlot::Slot(slot) => slot.clone(),
            TradeSlot::Socket(node) => self
                .equipment
                .sockets
                .iter()
                .find(|socket| socket.node_id == *node)
                .map_or_else(
                    || "Socket".to_owned(),
                    |socket| format!("Socket #{}", socket.index),
                ),
        }
    }

    /// Gives the place of the selection to the upgrades and the card of its item to the panel.
    fn apply_selection(&mut self, cx: &mut Context<Self>) {
        let place = self.selected_slot(cx).map(|slot| {
            let item = match &slot {
                TradeSlot::Slot(slot) => HoverPlace::Slot(slot.clone()),
                TradeSlot::Socket(node) => HoverPlace::Socket(*node),
            };
            UpgradePlace {
                named: matches!(self.selection, HoverPlace::Pool(_) | HoverPlace::Shared(_)),
                name: self.slot_name(&slot),
                item: self.build_item_at(&item, cx).map(|item| item.id),
                slot,
            }
        });
        self.upgrades
            .update(cx, |upgrades, cx| upgrades.set_place(place, cx));
        self.sync_selected_preview(cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::weapon_of_set;

    #[test]
    fn a_weapon_slot_moves_to_the_same_side_of_another_set() {
        assert_eq!(weapon_of_set("Weapon 1", 2), "Weapon 1 Swap");
        assert_eq!(weapon_of_set("Weapon 2 Swap", 1), "Weapon 2");
        assert_eq!(weapon_of_set("Weapon 2", 3), "Weapon 2 Set 3");
    }
}
