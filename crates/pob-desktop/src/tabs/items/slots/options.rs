//! Icons, equipped details, and tooltips for the items in the slot popovers.

use std::collections::BTreeSet;

use gpui::App;
use pob_core::Game;
use pob_session::BuildView;
use pob_session::views::items::card::build_item_icon;
use pob_session::views::items::pool::SlotChoice;
use rubigo::{OptionIcon, SelectEntry, SelectOption};

use super::ItemsTab;
use crate::assets::asset_path;
use crate::assets::item_art::item_art_asset;
use crate::tabs::items::select::option_tooltips::TooltipOption;

pub(super) struct SlotOptions {
    pub(super) entries: Vec<(SelectEntry, Option<u32>)>,
    pub(super) tooltips: Vec<Option<TooltipOption>>,
}

impl ItemsTab {
    pub(super) fn slot_options(
        &self,
        build: &BuildView,
        choices: Vec<SlotChoice>,
        slot: &str,
        socketed: &BTreeSet<u32>,
        cx: &App,
    ) -> SlotOptions {
        let manifest = self.manifest(cx);
        let game = build.game;
        let build_session = self.session.read(cx).build_session();
        let has_item_art = build_session
            .assets()
            .item_art_manifest(game)
            .ok()
            .flatten()
            .is_some();
        // Upstream counts every slot that is not inactive, and weapon swap slots never are.
        let equipped = |id| socketed.contains(&id) || build.items.iter().any(|item| item.id == id);
        let mut entries = Vec::with_capacity(choices.len() + 1);
        let mut tooltips = Vec::with_capacity(choices.len() + 1);
        entries.push((SelectEntry::option("None"), None));
        tooltips.push(None);
        for choice in choices {
            let mut option = SelectOption::new(if game == Game::Poe2 {
                choice.title
            } else {
                choice.label()
            });
            let item = build.all_items.iter().find(|item| item.id == choice.id);
            let art = item.and_then(|item| item_art_asset(build_session, game, item.into()));
            option.icon = art.as_ref().map(|art| OptionIcon::Asset(art.path.clone()));
            if game == Game::Poe2 {
                option.detail = equipped(choice.id).then(|| "(equipped)".into());
                if !has_item_art {
                    option.icon = item
                        .and_then(|item| build_item_icon(game, item))
                        .and_then(|key| manifest.as_ref()?.ui_icons.get(key))
                        .map(|path| OptionIcon::Asset(asset_path(game, path).into()));
                }
            }
            entries.push((SelectEntry::Option(option), Some(choice.id)));
            tooltips.push(item.map(|item| TooltipOption::Item {
                id: choice.id,
                raw: item.raw.clone(),
                card: build.item_cards.get(&choice.id).cloned().map(Box::new),
                art,
                slot: slot.to_owned(),
            }));
        }
        SlotOptions { entries, tooltips }
    }
}
