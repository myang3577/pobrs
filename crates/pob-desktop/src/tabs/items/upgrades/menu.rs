//! The context menu of a row.

use gpui::{Context, IntoElement};
use pob_build::trade::TradeSlot;
use pob_session::views::items::database::upgrades::UpgradeOrigin;
use rubigo::{ContextMenu, IconName, MenuItem};

use super::super::hover::HoverPlace;
use super::{UpgradeBrowser, UpgradeEvent, UpgradeRow};
use crate::widgets::context_menu::wiki::item_page;
use crate::widgets::context_menu::{
    copy_entry, ctrl_click_key, join_groups, object_menu, view_entry, wiki_entry,
};

impl UpgradeBrowser {
    /// `el` with the menu of `row`. An item of the build and a shared item have their menu of
    /// the page.
    pub(super) fn with_row_menu(
        &self,
        el: impl IntoElement,
        row: UpgradeRow,
        cx: &Context<Self>,
    ) -> ContextMenu {
        let origin = self.item(row).map(|item| item.origin);
        let (browser, tab) = (cx.entity().downgrade(), self.tab.clone());
        let id = format!("upgrade-menu-{:?}-{}", row.source, row.index);
        object_menu(id, el, move |_, cx| {
            let place = match origin {
                Some(UpgradeOrigin::Build(id)) => HoverPlace::Pool(id),
                Some(UpgradeOrigin::Shared(id)) => HoverPlace::Shared(id),
                Some(UpgradeOrigin::Database(_) | UpgradeOrigin::Trade) | None => {
                    return browser
                        .update(cx, |browser, cx| browser.row_menu(row, cx))
                        .unwrap_or_default();
                }
            };
            tab.update(cx, |tab, cx| tab.item_menu(&place, cx))
                .unwrap_or_default()
        })
    }

    /// The menu of the database item or the trade result of `row`.
    #[must_use]
    pub fn row_menu(&self, row: UpgradeRow, cx: &Context<Self>) -> Vec<MenuItem> {
        let Some(item) = self.item(row) else {
            return Vec::new();
        };
        let has_build = self.session.read(cx).build().is_some();
        let browser = cx.entity().downgrade();
        let (origin, raw) = (item.origin, item.item.raw.clone());
        let open_raw = raw.clone();
        let edit = view_entry("Edit", IconName::SquarePen, &browser, move |_, _, cx| {
            cx.emit(UpgradeEvent::Open(origin, open_raw.clone()));
        });
        let add_raw = raw.clone();
        let add = view_entry("Add to build", IconName::Plus, &browser, move |_, _, cx| {
            cx.emit(UpgradeEvent::Add(add_raw.clone()));
        });
        let target = self.equip_slot(item, cx);
        let can_equip = target.is_some();
        let is_click_slot = target == self.default_slot(item, false, cx);
        let label = match (&target, &self.place) {
            (Some(TradeSlot::Slot(slot)), _) => format!("Equip in {slot}"),
            (Some(TradeSlot::Socket(_)), Some(place)) => format!("Equip in {}", place.name),
            _ => "Equip".to_owned(),
        };
        let equip_raw = raw.clone();
        let equip = view_entry(label, IconName::Shirt, &browser, move |_, _, cx| {
            if let Some(slot) = target.clone() {
                cx.emit(UpgradeEvent::Equip(origin, equip_raw.clone(), slot));
            }
        });
        let page = item_page(&item.item.raw, &item.item.base_name);
        let copy = copy_entry(&browser, move |_, _, cx| {
            cx.emit(UpgradeEvent::Copy(raw.clone()));
        });
        let equip = if is_click_slot {
            equip.shortcut(ctrl_click_key())
        } else {
            equip
        };
        join_groups([
            vec![
                edit.disabled(!has_build),
                add.disabled(!has_build),
                equip.disabled(!can_equip),
            ],
            vec![copy],
            vec![wiki_entry(self.game, page)],
        ])
    }
}
