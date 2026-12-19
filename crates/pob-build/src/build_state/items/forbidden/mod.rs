//! Forbidden Flame and Forbidden Flesh stay a pair with the same notable (upstream
//! `ItemsTabClass:AddForbiddenJewelCounterpart` and `UpdateForbiddenJewelCounterpart`).

#[cfg(test)]
mod tests;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::game_data::GameDataBundle;

use super::controls::item_controls_meta;
use super::controls::rewrite::rewrite_selected_variant_lines;
use super::{new_raw_item, next_item_id};
use crate::BuildState;

const PAIRS: [(&str, &str); 2] = [
    ("Forbidden Flame", "Forbidden Flesh"),
    ("Forbidden Flesh", "Forbidden Flame"),
];

/// A Forbidden jewel and the name of its selected variant, which names the notable.
struct ForbiddenJewel {
    title: &'static str,
    counterpart: &'static str,
    variant: String,
}

fn forbidden_jewel(raw: &RawItem, data: &GameDataBundle) -> Option<ForbiddenJewel> {
    // The title follows the `Item Class` and `Rarity` lines.
    let (title, counterpart) = raw
        .text
        .lines()
        .take(3)
        .find_map(|line| PAIRS.into_iter().find(|(title, _)| *title == line.trim()))?;
    let meta = item_controls_meta(Game::Poe1, raw, Some(data));
    let selected = meta.selected_variant?;
    let variant = meta
        .variant_options
        .into_iter()
        .find(|option| option.id == selected)?
        .label;
    Some(ForbiddenJewel {
        title,
        counterpart,
        variant,
    })
}

/// Selects the variant named `label` of `item`. Returns false when the item has no such variant.
fn select_variant(item: &mut RawItem, label: &str, data: &GameDataBundle) -> bool {
    let meta = item_controls_meta(Game::Poe1, item, Some(data));
    let Some(option) = meta
        .variant_options
        .into_iter()
        .find(|option| option.label == label)
    else {
        return false;
    };
    item.variant = Some(option.id);
    item.text = rewrite_selected_variant_lines(&item.text, option.id);
    true
}

/// Moves the counterparts of a jewel from its `old` notable to its new one.
fn move_counterparts(
    doc: &mut BuildDocument,
    id: u32,
    jewel: &ForbiddenJewel,
    old: &str,
    data: &GameDataBundle,
) {
    for item in &mut doc.items {
        if item.id != id
            && forbidden_jewel(item, data)
                .is_some_and(|other| other.title == jewel.counterpart && other.variant == old)
        {
            select_variant(item, &jewel.variant, data);
        }
    }
}

/// Adds the counterpart of a jewel from the unique list when the build has none with its notable.
fn add_counterpart(doc: &mut BuildDocument, jewel: &ForbiddenJewel, data: &GameDataBundle) {
    let present = doc.items.iter().any(|item| {
        forbidden_jewel(item, data)
            .is_some_and(|other| other.title == jewel.counterpart && other.variant == jewel.variant)
    });
    let Some(unique) = data
        .uniques
        .iter()
        .find(|unique| unique.name == jewel.counterpart)
        .filter(|_| !present)
    else {
        return;
    };
    let mut item = new_raw_item(next_item_id(doc), &unique.raw);
    if select_variant(&mut item, &jewel.variant, data) {
        doc.items.push(item);
    }
}

impl BuildState {
    /// Pairs each Forbidden jewel that an edit added or moved to another notable. `before` is the
    /// build before the edit.
    pub(in crate::build_state) fn sync_forbidden_jewels(&mut self, before: Option<&BuildDocument>) {
        let Some(game_data) = self
            .active_build()
            .filter(|doc| doc.game == Game::Poe1)
            .and_then(|doc| self.game_data_shared(doc.game))
        else {
            return;
        };
        let data = &game_data.data;
        let Some((doc, _)) = &mut self.build else {
            return;
        };
        let changed: Vec<_> = doc
            .items
            .iter()
            .filter_map(|item| {
                let old =
                    before.and_then(|before| before.items.iter().find(|old| old.id == item.id));
                if old == Some(item) {
                    return None;
                }
                let jewel = forbidden_jewel(item, data)?;
                let old_variant = old
                    .and_then(|old| forbidden_jewel(old, data))
                    .filter(|old| old.title == jewel.title)
                    .map(|old| old.variant);
                (old_variant.as_ref() != Some(&jewel.variant)).then_some((
                    item.id,
                    jewel,
                    old_variant,
                ))
            })
            .collect();
        for (id, jewel, old_variant) in changed {
            if let Some(old) = old_variant {
                move_counterparts(doc, id, &jewel, &old, data);
            }
            add_counterpart(doc, &jewel, data);
        }
    }
}
