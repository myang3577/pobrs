//! The context menu of the card of the display item.

use gpui::Context;
use rubigo::{IconName, MenuItem};

use super::super::ItemsTab;
use super::super::pool::copy_item_entry;
use crate::widgets::context_menu::wiki::item_page;
use crate::widgets::context_menu::{join_groups, view_entry, wiki_entry};

impl ItemsTab {
    /// The menu of the card of the display item.
    #[must_use]
    pub fn display_item_menu(&self, cx: &Context<Self>) -> Vec<MenuItem> {
        let Some(build) = self.build(cx) else {
            return Vec::new();
        };
        let Some(item) = &build.display_item else {
            return Vec::new();
        };
        let tab = cx.entity().downgrade();
        let edit = view_entry("Edit", IconName::SquarePen, &tab, |tab, window, cx| {
            tab.edit_display_text(window, cx);
        });
        let copy = copy_item_entry(&tab, &item.raw);
        let raw = item.raw.clone();
        let share = view_entry(
            "Add to shared items",
            IconName::PackagePlus,
            &tab,
            move |tab, _, cx| {
                tab.share_text(raw.clone(), cx);
            },
        );
        let page = item_page(&item.raw, &item.craft_state.base_name);
        let trade = self.search_trade_entry(&item.raw, item.equipped_slot.clone(), cx);
        join_groups([
            vec![edit],
            vec![copy, share, trade],
            vec![wiki_entry(build.game, page)],
        ])
    }
}
