//! What a pasted or picked item takes from the equipped item of its slot: the anoint, the
//! enchantments, and the eldritch implicits in `PoE` 1 (upstream
//! `ItemsTabClass:CopyAnointsAndEldritchImplicits`), the anoints and the augments in `PoE` 2
//! (`ItemsTabClass:CopyAnointsAndAugments`).

mod listing;
#[cfg(test)]
mod tests;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::game_data::BaseItemDef;
use pob_poe1::item::ParsedItem;

pub(in crate::build_state) use self::listing::listing_text;
use super::controls::rewrite::rewrite_rune_lines;
use super::controls::{find_item_ref, item_controls_meta};
use super::craft::identity::resolve_item_base;
use super::craft::{crafted_item, item_craft_state_with_data, with_implicit_lines};
use super::reader::ItemReader;
use super::{active_item_set_ref, new_raw_item, validate_item_text};
use crate::{BuildError, BuildState, GameData, ItemCraftPatch, ItemCraftState, TaggedModLine};

const ELDRITCH: [&str; 2] = ["Searing Exarch", "Eater of Worlds"];

/// The slot whose item a new item takes from (`newItemType` upstream).
fn source_slot(game: Game, base: &BaseItemDef) -> &str {
    let tagged = |tags: &[&str]| base.tags.iter().any(|tag| tags.contains(&tag.as_str()));
    match game {
        Game::Poe1 if base.weapon.is_some() => "Weapon 1",
        Game::Poe2 if tagged(&["onehand", "twohand"]) => "Weapon 1",
        Game::Poe2 if tagged(&["shield", "focus"]) => "Weapon 2",
        _ => &base.item_type,
    }
}

fn lines_of<'a>(
    craft: &'a ItemCraftState,
    tag: &'a str,
) -> impl Iterator<Item = &'a TaggedModLine> {
    craft.mods.iter().filter(move |line| line.tag == tag)
}

fn add(line: &TaggedModLine) -> ItemCraftPatch {
    ItemCraftPatch {
        add_mod: Some(line.clone()),
        ..ItemCraftPatch::default()
    }
}

/// The enchantments of a `PoE` 1 item as written in its text. A `{crafted}` line of the implicit
/// block is an enchantment too, such as a saved anoint (`ItemClass:ParseRaw`).
fn poe1_enchants(item: &RawItem, game_data: &GameData) -> Vec<String> {
    let reader = ItemReader::new(Game::Poe1, Some(game_data));
    let Ok(parser) = reader.mod_parser().poe1() else {
        return Vec::new();
    };
    ParsedItem::from_raw_item(item, reader.poe1_options(), parser)
        .enchants
        .into_iter()
        .map(|line| line.raw)
        .collect()
}

/// What a new `PoE` 1 item takes: enchantment lines, and the patches of the eldritch implicits.
struct Poe1Copy {
    enchants: Vec<String>,
    patches: Vec<ItemCraftPatch>,
}

fn poe1_copy(
    new: &ItemCraftState,
    mirrored: bool,
    new_enchants: usize,
    base: &BaseItemDef,
    current: &ItemCraftState,
    current_enchants: Vec<String>,
) -> Poe1Copy {
    let mut copy = Poe1Copy {
        enchants: Vec::new(),
        patches: Vec::new(),
    };
    // An amulet with more than one anoint, such as Stranglegasp, gives none.
    let anointed = new.anoint_slots > 0 && new_enchants == 0 && current_enchants.len() == 1;
    if anointed {
        copy.enchants.clone_from(&current_enchants);
    }
    if new
        .influences
        .iter()
        .any(|name| !ELDRITCH.contains(&name.as_str()))
    {
        return copy;
    }
    let modifiable = !(new.corrupted || mirrored);
    let armor = matches!(
        base.item_type.as_str(),
        "Helmet" | "Body Armour" | "Gloves" | "Boots"
    );
    let eldritch: Vec<_> = current
        .influences
        .iter()
        .filter(|name| ELDRITCH.contains(&name.as_str()))
        .cloned()
        .collect();
    if armor
        && matches!(new.rarity.as_str(), "NORMAL" | "MAGIC" | "RARE")
        && lines_of(new, "implicit").count() == 0
        && modifiable
        && !eldritch.is_empty()
    {
        copy.patches.extend(lines_of(current, "implicit").map(add));
        copy.patches.push(ItemCraftPatch {
            influences: Some(eldritch),
            ..ItemCraftPatch::default()
        });
    }
    // Harvest and Heist enchantments.
    if (base.weapon.is_some() || base.item_type == "Body Armour")
        && new_enchants == 0
        && !anointed
        && modifiable
    {
        copy.enchants = current_enchants;
    }
    copy
}

fn poe2_patches(
    new: &ItemCraftState,
    current: &ItemCraftState,
    modifiable: bool,
) -> Vec<ItemCraftPatch> {
    if new.anoint_slots > 0 && lines_of(new, "enchant").count() == 0 && modifiable {
        lines_of(current, "enchant").map(add).collect()
    } else {
        Vec::new()
    }
}

/// Copies the runes of `current` into the empty sockets of `item`. A modifiable item gets
/// sockets up to the number of `current` that its base allows.
fn with_augments(
    item: RawItem,
    base: &BaseItemDef,
    current: &RawItem,
    modifiable: bool,
    game_data: &GameData,
) -> Result<RawItem, BuildError> {
    let new_meta = item_controls_meta(Game::Poe2, &item, Some(game_data));
    let limit = base.socket_limit.unwrap_or(0);
    if (new_meta.rune_sockets == 0 && limit == 0) || new_meta.runes.iter().any(Option::is_some) {
        return Ok(item);
    }
    let current_meta = item_controls_meta(Game::Poe2, current, Some(game_data));
    let item = if modifiable && new_meta.rune_sockets < current_meta.rune_sockets {
        let sockets = current_meta.rune_sockets.min(limit);
        let patch = ItemCraftPatch {
            sockets: Some(vec!["S"; sockets as usize].join(" ")),
            ..ItemCraftPatch::default()
        };
        crafted_item(Game::Poe2, &item, &[patch], game_data)?
    } else {
        item
    };
    let meta = item_controls_meta(Game::Poe2, &item, Some(game_data));
    let mut runes = current_meta.runes.into_iter().flatten();
    let next: Vec<_> = (0..meta.rune_sockets)
        .map(|_| {
            runes
                .next()
                .filter(|rune| meta.compatible_runes.contains(rune))
        })
        .collect();
    let mut item = item;
    item.text = rewrite_rune_lines(&item.text, &next);
    Ok(item)
}

impl BuildState {
    /// Returns `raw_text` with what it takes from the equipped item of its slot, as upstream does
    /// for a pasted item or an item from the unique list.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, `raw_text` is empty, or the game data of the build
    /// is not loaded.
    pub fn migrated_item_text(&self, raw_text: &str) -> Result<String, BuildError> {
        let doc = self.active_build_ref()?;
        let game = doc.game;
        let game_data = self
            .game_data(game)
            .ok_or(BuildError::GameDataNotLoaded(game))?;
        let item = new_raw_item(0, validate_item_text(raw_text)?);
        migrated(doc, game_data, item, None)
    }
}

/// The equipped item of `slot`, or of the slot of the base of `item` without one.
fn source_item<'a>(
    doc: &'a BuildDocument,
    base: &BaseItemDef,
    slot: Option<&str>,
) -> Option<&'a RawItem> {
    let slot = slot.unwrap_or_else(|| source_slot(doc.game, base));
    active_item_set_ref(doc)
        .and_then(|set| set.slots.iter().find(|assignment| assignment.name == slot))
        .filter(|assignment| assignment.item_id > 0)
        .and_then(|assignment| find_item_ref(doc, assignment.item_id).ok())
}

/// `item` with what it takes from the equipped item of `slot`, or of the slot of its base.
fn migrated(
    doc: &BuildDocument,
    game_data: &GameData,
    item: RawItem,
    slot: Option<&str>,
) -> Result<String, BuildError> {
    let game = doc.game;
    let new = item_craft_state_with_data(game, &item, Some(game_data));
    let Some(base) = resolve_item_base(game, &item.text, &new.base_name, game_data) else {
        return Ok(item.text);
    };
    let Some(current) = source_item(doc, base, slot) else {
        return Ok(item.text);
    };
    let current_state = item_craft_state_with_data(game, current, Some(game_data));
    let mirrored = item.text.lines().any(|line| line.trim() == "Mirrored");
    let migrated = match game {
        Game::Poe1 => {
            let new_enchants = poe1_enchants(&item, game_data).len();
            let copy = poe1_copy(
                &new,
                mirrored,
                new_enchants,
                base,
                &current_state,
                poe1_enchants(current, game_data),
            );
            // Upstream writes the enchantments before the implicits.
            let item = with_implicit_lines(game, &item, &copy.enchants, game_data);
            crafted_item(game, &item, &copy.patches, game_data)?
        }
        Game::Poe2 => {
            // Tabula Rasa has jewel sockets, not augment sockets.
            if new.name.starts_with("Tabula Rasa") {
                return Ok(item.text);
            }
            let sanctified = item.text.lines().any(|line| line.trim() == "Sanctified");
            let modifiable = !(new.corrupted || mirrored || sanctified);
            let anointed = crafted_item(
                game,
                &item,
                &poe2_patches(&new, &current_state, modifiable),
                game_data,
            )?;
            with_augments(anointed, base, current, modifiable, game_data)?
        }
    };
    Ok(migrated.text)
}
