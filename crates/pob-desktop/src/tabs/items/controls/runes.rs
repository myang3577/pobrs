//! The "Rune #i" drop-downs of a `PoE` 2 item, with the runes that fit it.

use std::collections::BTreeMap;

use gpui::{Context, Div, ParentElement, SharedString, Subscription};
use pob_build::RuneOption;
use pob_core::Game;
use pob_session::views::DisplayItemView;
use pob_session::views::items::crafting::properties::rune_entries;
use rubigo::{OptionIcon, SelectEntry, SelectOption};

use super::ItemControls;
use super::layout::{control_row, section, select_with};
use crate::assets::item_art::{base_art_path, item_art_cache, item_art_manifest};
use crate::tabs::items::select::choice::Choice;

/// A rune drop-down.
struct RuneBox {
    choice: Choice<Option<String>>,
    _subscription: Subscription,
}

/// The rune drop-downs of the item, and the rune catalog of the game.
#[derive(Default)]
pub(super) struct RuneControls {
    boxes: Vec<RuneBox>,
    catalog: Vec<RuneOption>,
}

impl RuneControls {
    /// Keeps the rune catalog of the game, for the lines of the runes.
    pub(super) fn set_catalog(&mut self, catalog: Vec<RuneOption>) {
        self.catalog = catalog;
    }

    /// Shows the runes of `item`.
    pub(super) fn sync(
        controls: &mut ItemControls,
        item: &DisplayItemView,
        busy: bool,
        cx: &mut Context<ItemControls>,
    ) {
        let runes = if controls.game == Game::Poe2 {
            item.controls.runes.as_slice()
        } else {
            &[]
        };
        controls.runes.boxes.truncate(runes.len());
        while controls.runes.boxes.len() < runes.len() {
            let index = controls.runes.boxes.len();
            let art_cache = item_art_cache(cx);
            let (choice, subscription) = Choice::new(
                select_with(
                    format!("item-rune-{index}"),
                    format!("Rune #{}", index + 1),
                    "",
                    |select, _| select.image_cache(art_cache),
                    cx,
                ),
                move |c: &ItemControls| c.runes.boxes.get(index).map(|rune| &rune.choice),
                move |c: &mut ItemControls, rune: Option<String>, cx| {
                    let item_id = c.item_id;
                    c.edit(
                        move |session| session.set_item_rune(item_id, index, rune),
                        cx,
                    );
                },
                cx,
            );
            controls.runes.boxes.push(RuneBox {
                choice,
                _subscription: subscription,
            });
        }
        let compatible = &item.controls.compatible_runes;
        let manifest = (!runes.is_empty())
            .then(|| item_art_manifest(controls.session.read(cx).build_session(), controls.game))
            .flatten();
        let icons: BTreeMap<&str, SharedString> = manifest
            .iter()
            .flat_map(|manifest| {
                controls.runes.catalog.iter().filter_map(|rune| {
                    Some((rune.name.as_str(), base_art_path(manifest, &rune.base_id)?))
                })
            })
            .collect();
        for (rune, current) in controls.runes.boxes.iter_mut().zip(runes) {
            let entries = rune_entries(current.as_deref(), compatible, &controls.runes.catalog)
                .into_iter()
                .map(|(label, name)| {
                    let mut option = SelectOption::new(label);
                    option.icon = name
                        .as_deref()
                        .and_then(|name| icons.get(name).cloned())
                        .map(OptionIcon::Asset);
                    (SelectEntry::Option(option), name)
                })
                .collect();
            rune.choice.set_entries(entries, Some(current), busy, cx);
        }
    }

    /// The rune rows, or nothing for an item without rune sockets.
    pub(super) fn render(&self, cx: &mut Context<ItemControls>) -> Option<Div> {
        if self.boxes.is_empty() {
            return None;
        }
        Some(
            section().children(self.boxes.iter().enumerate().map(|(index, rune)| {
                control_row(
                    format!("Rune #{}", index + 1),
                    rune.choice.tagged(cx),
                    true,
                    cx,
                )
            })),
        )
    }
}
