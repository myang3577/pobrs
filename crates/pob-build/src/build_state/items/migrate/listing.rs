//! The text of a trade listing as the buyer would use it: the anoint, the enchantments, the
//! eldritch implicits, or the augments copied from the equipped item or removed (the result
//! behaviours of `TradeQuery.lua`).

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};

use super::{ELDRITCH, migrated, poe1_enchants, source_item};
use crate::build_state::items::controls::item_controls_meta;
use crate::build_state::items::controls::rewrite::rewrite_rune_lines;
use crate::build_state::items::craft::identity::resolve_item_base;
use crate::build_state::items::craft::{crafted_item, item_craft_state_with_data};
use crate::build_state::items::new_raw_item;
use crate::trade::{TradeModsMode, TradeResultMods};
use crate::{BuildError, GameData, ItemCraftPatch};

/// `item` without its mods with the tags of `tags`.
fn without_tagged(
    game: Game,
    item: &RawItem,
    tags: &[&str],
    game_data: &GameData,
) -> Result<RawItem, BuildError> {
    let state = item_craft_state_with_data(game, item, Some(game_data));
    // From the last mod, so each index stays the index of the state before the patch.
    let patches: Vec<ItemCraftPatch> = state
        .mods
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, line)| tags.contains(&line.tag.as_str()))
        .map(|(index, _)| ItemCraftPatch {
            remove_mod_index: Some(index),
            ..ItemCraftPatch::default()
        })
        .collect();
    crafted_item(game, item, &patches, game_data)
}

/// Whether a `PoE` 1 item has an eldritch influence.
fn is_eldritch(game: Game, item: &RawItem, game_data: &GameData) -> bool {
    item_craft_state_with_data(game, item, Some(game_data))
        .influences
        .iter()
        .any(|name| ELDRITCH.contains(&name.as_str()))
}

/// `item` without its augments (`PoE` 2). Its sockets stay.
fn without_augments(item: RawItem, game_data: &GameData) -> RawItem {
    let meta = item_controls_meta(Game::Poe2, &item, Some(game_data));
    if meta.runes.iter().all(Option::is_none) {
        return item;
    }
    let text = rewrite_rune_lines(&item.text, &vec![None; meta.runes.len()]);
    RawItem { text, ..item }
}

/// `item` without its anoint or enchantments.
fn without_anoints(
    item: &RawItem,
    game_data: &GameData,
    game: Game,
) -> Result<RawItem, BuildError> {
    without_tagged(game, item, &["enchant"], game_data)
}

/// `item` without the added mods (eldritch implicits or augments).
fn without_added(item: RawItem, game_data: &GameData, game: Game) -> Result<RawItem, BuildError> {
    match game {
        Game::Poe1 if is_eldritch(game, &item, game_data) => {
            without_tagged(game, &item, &["implicit"], game_data)
        }
        Game::Poe1 => Ok(item),
        Game::Poe2 => Ok(without_augments(item, game_data)),
    }
}

/// `item` without the kinds of mods that `mods` copies and that `current` has, so that the copy
/// replaces them.
fn without_copied(
    item: RawItem,
    current: &RawItem,
    mods: TradeResultMods,
    game_data: &GameData,
    game: Game,
) -> Result<RawItem, BuildError> {
    let mut item = item;
    if mods.anoints == TradeModsMode::CopyCurrent {
        let has_anoint = match game {
            // Upstream copies only a single anoint.
            Game::Poe1 => poe1_enchants(current, game_data).len() == 1,
            Game::Poe2 => !poe2_enchants(current, game_data).is_empty(),
        };
        if has_anoint {
            item = without_anoints(&item, game_data, game)?;
        }
    }
    if mods.added == TradeModsMode::CopyCurrent {
        let has_added = match game {
            Game::Poe1 => is_eldritch(game, current, game_data),
            Game::Poe2 => item_controls_meta(game, current, Some(game_data))
                .runes
                .iter()
                .any(Option::is_some),
        };
        if has_added {
            item = without_added(item, game_data, game)?;
        }
    }
    Ok(item)
}

/// The enchantment lines of a `PoE` 2 item.
fn poe2_enchants(item: &RawItem, game_data: &GameData) -> Vec<String> {
    item_craft_state_with_data(Game::Poe2, item, Some(game_data))
        .mods
        .into_iter()
        .filter(|line| line.tag == "enchant")
        .map(|line| line.text)
        .collect()
}

/// The text of the listing `text` for `slot` after `mods`: removed mods go, and copied mods come
/// from the equipped item of `slot`. A text that the edit cannot read stays as it is.
pub(in crate::build_state) fn listing_text(
    doc: &BuildDocument,
    game_data: &GameData,
    text: &str,
    slot: Option<&str>,
    mods: TradeResultMods,
) -> String {
    let game = doc.game;
    let edited = || -> Result<String, BuildError> {
        let mut item = new_raw_item(0, text);
        if mods.anoints == TradeModsMode::Remove {
            item = without_anoints(&item, game_data, game)?;
        }
        if mods.added == TradeModsMode::Remove {
            item = without_added(item, game_data, game)?;
        }
        let copies = [mods.anoints, mods.added].contains(&TradeModsMode::CopyCurrent);
        if !copies {
            return Ok(item.text);
        }
        let state = item_craft_state_with_data(game, &item, Some(game_data));
        let Some(base) = resolve_item_base(game, &item.text, &state.base_name, game_data) else {
            return Ok(item.text);
        };
        let Some(current) = source_item(doc, base, slot) else {
            return Ok(item.text);
        };
        let item = without_copied(item, current, mods, game_data, game)?;
        migrated(doc, game_data, item, slot)
    };
    edited().unwrap_or_else(|_| text.to_owned())
}
