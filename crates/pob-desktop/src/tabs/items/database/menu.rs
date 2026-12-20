//! The context menu of a row of an item database, and the slot that equips its item.

use gpui::{Context, IntoElement};
use pob_session::views::items::database::{CatalogItem, DatabaseKind, catalog_item_matches_slot};
use pob_session::views::items::pool::resolve_ctrl_click_slot;
use rubigo::{ContextMenu, IconName, MenuItem};

use super::{DatabaseBrowser, DatabaseEvent};
use crate::widgets::context_menu::wiki::item_page;
use crate::widgets::context_menu::{
    copy_entry, ctrl_click_key, join_groups, object_menu, view_entry, wiki_entry,
};

impl DatabaseBrowser {
    /// `row` with the menu of item `index` of database `kind`.
    pub(super) fn with_row_menu(
        row: impl IntoElement,
        kind: DatabaseKind,
        index: usize,
        cx: &Context<Self>,
    ) -> ContextMenu {
        let browser = cx.entity().downgrade();
        let id = format!("db-{}-menu-{index}", kind.noun());
        object_menu(id, row, move |_, cx| {
            browser
                .update(cx, |browser, cx| browser.row_menu(kind, index, cx))
                .unwrap_or_default()
        })
    }

    /// The menu of item `index` of database `kind`.
    #[must_use]
    pub fn row_menu(&self, kind: DatabaseKind, index: usize, cx: &Context<Self>) -> Vec<MenuItem> {
        let Some(item) = self.item_at(kind, index) else {
            return Vec::new();
        };
        let has_build = self.session.read(cx).build().is_some();
        let browser = cx.entity().downgrade();
        let raw = item.raw.clone();
        let add = view_entry(
            "Add to build",
            IconName::Plus,
            &browser,
            move |this, _, cx| {
                let raw = raw.clone();
                this.session.update(cx, |session, cx| {
                    session.run_edit(move |session| session.add_item(&raw), cx);
                });
            },
        );
        let target = self.equip_target(item, false, cx);
        let can_equip = target.is_some();
        let raw = item.raw.clone();
        let equip = view_entry("Equip", IconName::Shirt, &browser, move |this, _, cx| {
            let (Some(slot), raw) = (target.clone(), raw.clone()) else {
                return;
            };
            this.session.update(cx, |session, cx| {
                session.run_edit(move |session| session.equip_custom_item(&slot, &raw), cx);
            });
        });
        let raw = item.raw.clone();
        let copy = copy_entry(&browser, move |_, _, cx| {
            cx.emit(DatabaseEvent::Copy(raw.clone()));
        });
        let page = item_page(&item.raw, &item.base_name);
        join_groups([
            vec![
                add.disabled(!has_build),
                equip.shortcut(ctrl_click_key()).disabled(!can_equip),
            ],
            vec![copy],
            vec![wiki_entry(self.game, page)],
        ])
    }

    /// The slot that a Ctrl+click (with Shift for the other weapon set) on `item` equips it in.
    pub(super) fn equip_target(
        &self,
        item: &CatalogItem,
        shift: bool,
        cx: &Context<Self>,
    ) -> Option<String> {
        let build = self.session.read(cx).build()?;
        let game = self.game;
        let slots = &build.equipment_slots;
        resolve_ctrl_click_slot(
            item.default_slot.as_deref(),
            build.sets.weapon_set,
            shift,
            |slot| slots.iter().any(|s| s == slot) && catalog_item_matches_slot(game, slot, item),
        )
    }
}
