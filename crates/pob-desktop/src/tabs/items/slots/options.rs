//! Icons and equipped details for the items in the slot popovers.

use std::collections::BTreeSet;

use gpui::App;
use pob_core::Game;
use pob_workbench::BuildView;
use pob_workbench::views::items::card::build_item_icon;
use pob_workbench::views::items::pool::SlotChoice;
use pob_workbench::views::items::slots::is_inactive_weapon_slot;
use rubigo::{SelectEntry, SelectOption};

use super::ItemsTab;
use crate::assets::asset_path;

impl ItemsTab {
    pub(super) fn slot_options(
        &self,
        build: &BuildView,
        choices: Vec<SlotChoice>,
        socketed: &BTreeSet<u32>,
        cx: &App,
    ) -> Vec<(SelectEntry, Option<u32>)> {
        let manifest = self.manifest(cx);
        let game = build.game;
        let equipped = |id| {
            socketed.contains(&id)
                || build.items.iter().any(|item| {
                    item.id == id && !is_inactive_weapon_slot(&item.slot, build.sets.weapon_set)
                })
        };
        std::iter::once((SelectEntry::option("None"), None))
            .chain(choices.into_iter().map(|choice| {
                let mut option = SelectOption::new(if game == Game::Poe2 {
                    choice.title
                } else {
                    choice.label()
                });
                if game == Game::Poe2 {
                    let item = build.all_items.iter().find(|item| item.id == choice.id);
                    option.icon = item
                        .and_then(|item| build_item_icon(game, item))
                        .and_then(|key| manifest.as_ref()?.ui_icons.get(key))
                        .map(|path| asset_path(game, path).into());
                    option.detail = equipped(choice.id).then(|| "(equipped)".into());
                }
                (SelectEntry::Option(option), Some(choice.id))
            }))
            .collect()
    }
}
