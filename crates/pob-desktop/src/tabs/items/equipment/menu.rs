//! The "..." menu of the "Gear" panel: the sets, and the commands for all items of the build.

use gpui::{Context, IntoElement};
use pob_build::SetKind;
use rubigo::{IconName, Menu, MenuItem};

use super::super::ItemsTab;
use super::super::hover::tagged;
use crate::widgets::context_menu::{danger_entry, join_groups, view_entry};

/// The name of a set that "New gear set" makes.
const NEW_SET_NAME: &str = "New gear set";

impl ItemsTab {
    /// The button of the menu.
    pub(super) fn render_gear_menu(cx: &Context<Self>) -> impl IntoElement + use<> {
        let tab = cx.entity().downgrade();
        let menu = Menu::new("gear-more", "More tools for your gear", move |_, cx| {
            tab.update(cx, |tab, cx| tab.gear_menu(cx))
                .unwrap_or_default()
        })
        .icon_only(IconName::Ellipsis);
        tagged("gear-more".to_owned(), menu)
    }

    /// The entries of the menu. Empty without a build.
    #[must_use]
    pub fn gear_menu(&self, cx: &Context<Self>) -> Vec<MenuItem> {
        let Some(build) = self.build(cx) else {
            return Vec::new();
        };
        let tab = cx.entity().downgrade();
        let locked = !self.pool_can_edit(cx);
        let empty = build.all_items.is_empty();
        join_groups([
            vec![
                view_entry("New gear set", IconName::Plus, &tab, |tab, _, cx| {
                    tab.add_item_set(cx);
                })
                .disabled(locked),
                view_entry(
                    "Manage gear sets…",
                    IconName::Settings2,
                    &tab,
                    |tab, _, cx| tab.manage_gear_sets(cx),
                ),
            ],
            vec![
                view_entry(
                    "Trade for these items…",
                    IconName::ShoppingCart,
                    &tab,
                    Self::open_trade_search,
                ),
                view_entry(
                    "Show all items",
                    IconName::Search,
                    &tab,
                    |tab, window, cx| {
                        tab.show_all_items(window, cx);
                    },
                )
                // The editor takes the place of the list.
                .disabled(empty || self.is_editing(cx)),
                view_entry("Sort items", IconName::Layers, &tab, |tab, _, cx| {
                    tab.sort_pool(cx);
                })
                .disabled(locked || empty),
            ],
            vec![
                danger_entry("Delete items not used", &tab, |tab, _, cx| {
                    tab.delete_unused(cx);
                })
                .disabled(locked || self.unused_ids(cx).is_empty()),
            ],
        ])
    }

    /// Adds an empty item set to the build and shows it.
    fn add_item_set(&self, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.run_edit(
                |session| session.create_set(SetKind::ItemSet, Some(NEW_SET_NAME.to_owned()), true),
                cx,
            );
        });
    }
}
