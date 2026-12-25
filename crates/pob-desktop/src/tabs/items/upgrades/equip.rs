//! Where the Equip button and a Ctrl+click put an item of the list.

use gpui::App;
use pob_build::trade::TradeSlot;
use pob_session::views::items::database::upgrades::{UpgradeItem, UpgradeOrigin};
use pob_session::views::items::database::{SlotRules, catalog_item_matches_slot};
use pob_session::views::items::pool::resolve_ctrl_click_slot;

use super::UpgradeBrowser;
use super::filters::SlotFilter;

/// The text of the Equip button of an item that goes to `slot`. It names the slot in a list that
/// `filter` makes for other slots than the selected one.
pub(super) fn equip_text(filter: &SlotFilter, slot: Option<&TradeSlot>) -> String {
    match (filter, slot) {
        (SlotFilter::Any | SlotFilter::Named(_), Some(TradeSlot::Slot(slot))) => {
            format!("Equip in {slot}")
        }
        _ => "Equip".to_owned(),
    }
}

impl UpgradeBrowser {
    /// The slot that a Ctrl+click (with Shift for the other slot) on `item` equips it in.
    pub(super) fn default_slot(
        &self,
        item: &UpgradeItem,
        shift: bool,
        cx: &App,
    ) -> Option<TradeSlot> {
        let build = self.session.read(cx).build()?;
        let primary = match (item.origin, &item.slots) {
            // A trade result goes to the slot of its search.
            (UpgradeOrigin::Trade, Some(slots)) => slots.first(),
            _ => item.item.default_slot.as_ref(),
        };
        let slot = resolve_ctrl_click_slot(
            primary.map(String::as_str),
            build.sets.weapon_set,
            shift,
            |slot| match &item.slots {
                Some(slots) => slots.iter().any(|known| known == slot),
                None => {
                    build.equipment_slots.iter().any(|known| known == slot)
                        && catalog_item_matches_slot(
                            SlotRules::of(self.game, Some(build)),
                            slot,
                            &item.item,
                        )
                }
            },
        );
        slot.map(TradeSlot::Slot)
    }

    /// Where the Equip button of `item` puts it: the selected slot, or the slot of the item while
    /// the list shows the items of other slots.
    pub(super) fn equip_slot(&self, item: &UpgradeItem, cx: &App) -> Option<TradeSlot> {
        match (&self.filters.slot, &self.place) {
            (SlotFilter::Selected, Some(place)) => match &place.slot {
                // Only the calculation knows whether the socket takes the jewel.
                TradeSlot::Socket(_) if !self.ranking.fits(&item.item.raw) => None,
                slot => Some(slot.clone()),
            },
            _ => self
                .default_slot(item, false, cx)
                .filter(|slot| !self.is_equipped_in(item, slot, cx)),
        }
    }

    /// Whether `item` is the item of the build in `slot`.
    pub(super) fn is_equipped_in(&self, item: &UpgradeItem, slot: &TradeSlot, cx: &App) -> bool {
        let (UpgradeOrigin::Build(id), TradeSlot::Slot(slot)) = (item.origin, slot) else {
            return false;
        };
        self.session.read(cx).build().is_some_and(|build| {
            build
                .items
                .iter()
                .any(|item| item.id == id && item.slot == *slot)
        })
    }
}

#[cfg(test)]
mod tests {
    use pob_build::trade::TradeSlot;

    use super::super::filters::SlotFilter;
    use super::equip_text;

    #[test]
    fn the_equip_button_names_a_slot_that_is_not_the_selected_one() {
        let ring = TradeSlot::Slot("Ring 1".to_owned());
        let named = SlotFilter::Named("Ring".to_owned());
        assert_eq!(equip_text(&SlotFilter::Selected, Some(&ring)), "Equip");
        assert_eq!(equip_text(&SlotFilter::Any, Some(&ring)), "Equip in Ring 1");
        assert_eq!(equip_text(&named, Some(&ring)), "Equip in Ring 1");
        assert_eq!(equip_text(&SlotFilter::Any, None), "Equip");
    }
}
