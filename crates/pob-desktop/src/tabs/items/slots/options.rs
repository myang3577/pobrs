//! Icons, equipped details, and tooltips for the items in the slot popovers.

use std::collections::BTreeSet;

use gpui::App;
use pob_core::Game;
use pob_session::BuildView;
use pob_session::views::items::card::build_item_icon;
use pob_session::views::items::pool::SlotChoice;
use rubigo::{SelectEntry, SelectOption};

use super::ItemsTab;
use crate::assets::asset_path;
use crate::assets::item_art::item_art_asset_path;
use crate::tabs::items::select::option_tooltips::TooltipOption;

/// The tooltips of the options of [`ItemsTab::slot_options`]: the card and the stat changes of
/// each item in `slot`. The "None" option has none.
pub(super) fn slot_tooltips(
    build: &BuildView,
    choices: &[SlotChoice],
    slot: &str,
) -> Vec<Option<TooltipOption>> {
    let items = choices.iter().map(|choice| {
        let item = build.all_items.iter().find(|item| item.id == choice.id)?;
        Some(TooltipOption::Item {
            id: choice.id,
            raw: item.raw.clone(),
            card: build.item_cards.get(&choice.id).cloned().map(Box::new),
            slot: slot.to_owned(),
        })
    });
    std::iter::once(None).chain(items).collect()
}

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
        let build_session = self.session.read(cx).build_session();
        let has_item_art = build_session
            .assets()
            .item_art_manifest(game)
            .ok()
            .flatten()
            .is_some();
        // Upstream counts every slot that is not inactive, and weapon swap slots never are.
        let equipped = |id| socketed.contains(&id) || build.items.iter().any(|item| item.id == id);
        std::iter::once((SelectEntry::option("None"), None))
            .chain(choices.into_iter().map(|choice| {
                let mut option = SelectOption::new(if game == Game::Poe2 {
                    choice.title
                } else {
                    choice.label()
                });
                let item = build.all_items.iter().find(|item| item.id == choice.id);
                if has_item_art {
                    option.icon = item.and_then(|item| {
                        item_art_asset_path(
                            build_session,
                            game,
                            &item.raw,
                            Some(&item.craft_state.base_name),
                            item.base_id.as_deref(),
                        )
                    });
                } else if game == Game::Poe2 {
                    option.icon = item
                        .and_then(|item| build_item_icon(game, item))
                        .and_then(|key| manifest.as_ref()?.ui_icons.get(key))
                        .map(|path| asset_path(game, path).into());
                }
                if game == Game::Poe2 {
                    option.detail = equipped(choice.id).then(|| "(equipped)".into());
                }
                (SelectEntry::Option(option), Some(choice.id))
            }))
            .collect()
    }
}
