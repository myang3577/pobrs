//! What a pasted or picked item takes from the equipped item of its slot: the anoint, the
//! enchantments, and the eldritch implicits in `PoE` 1 (upstream
//! `ItemsTabClass:CopyAnointsAndEldritchImplicits`), the anoints and the augments in `PoE` 2
//! (`ItemsTabClass:CopyAnointsAndAugments`).

#[cfg(test)]
mod tests;

use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle};

use super::control_rewrite::rewrite_rune_lines;
use super::controls::{find_item_ref, item_controls_meta};
use super::craft::identity::resolve_item_base;
use super::craft::{crafted_item, item_craft_state_with_data};
use super::{active_item_set_ref, new_raw_item, validate_item_text};
use crate::{AppError, AppState, ItemCraftPatch, ItemCraftState, TaggedModLine};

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

fn poe1_patches(
    new: &ItemCraftState,
    base: &BaseItemDef,
    current: &ItemCraftState,
) -> Vec<ItemCraftPatch> {
    let mut patches = Vec::new();
    let new_enchants = lines_of(new, "enchant").count();
    let current_enchants: Vec<_> = lines_of(current, "enchant").collect();
    // An amulet with more than one anoint, such as Stranglegasp, gives none.
    let anointed = new.anoint_slots > 0 && new_enchants == 0 && current_enchants.len() == 1;
    if anointed {
        patches.extend(current_enchants.iter().copied().map(add));
    }
    if new
        .influences
        .iter()
        .any(|name| !ELDRITCH.contains(&name.as_str()))
    {
        return patches;
    }
    let modifiable = !(new.corrupted || new.mirrored);
    let armour = matches!(
        base.item_type.as_str(),
        "Helmet" | "Body Armour" | "Gloves" | "Boots"
    );
    let eldritch: Vec<_> = current
        .influences
        .iter()
        .filter(|name| ELDRITCH.contains(&name.as_str()))
        .cloned()
        .collect();
    if armour
        && matches!(new.rarity.as_str(), "NORMAL" | "MAGIC" | "RARE")
        && lines_of(new, "implicit").count() == 0
        && modifiable
        && !eldritch.is_empty()
    {
        patches.extend(lines_of(current, "implicit").map(add));
        patches.push(ItemCraftPatch {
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
        patches.extend(current_enchants.into_iter().map(add));
    }
    patches
}

fn poe2_patches(
    new: &ItemCraftState,
    current: &ItemCraftState,
    sanctified: bool,
) -> Vec<ItemCraftPatch> {
    let modifiable = !(new.corrupted || new.mirrored || sanctified);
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
    data: &GameDataBundle,
) -> Result<RawItem, AppError> {
    let new_meta = item_controls_meta(Game::Poe2, &item, Some(data));
    let limit = base.socket_limit.unwrap_or(0);
    if (new_meta.rune_sockets == 0 && limit == 0) || new_meta.runes.iter().any(Option::is_some) {
        return Ok(item);
    }
    let current_meta = item_controls_meta(Game::Poe2, current, Some(data));
    let item = if modifiable && new_meta.rune_sockets < current_meta.rune_sockets {
        let sockets = current_meta.rune_sockets.min(limit);
        let patch = ItemCraftPatch {
            sockets: Some(vec!["S"; sockets as usize].join(" ")),
            ..ItemCraftPatch::default()
        };
        crafted_item(Game::Poe2, &item, &[patch], data)?
    } else {
        item
    };
    let meta = item_controls_meta(Game::Poe2, &item, Some(data));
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

impl AppState {
    /// Returns `raw_text` with what it takes from the equipped item of its slot, as upstream does
    /// for a pasted item or an item from the unique list.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, `raw_text` is empty, or the game data of the build
    /// is not loaded.
    pub fn migrated_item_text(&self, raw_text: &str) -> Result<String, AppError> {
        let doc = self.active_build_ref()?;
        let game = doc.game;
        let data = &self
            .bundle(game)
            .ok_or(AppError::BundleNotLoaded(game))?
            .data;
        let item = new_raw_item(0, validate_item_text(raw_text)?);
        let new = item_craft_state_with_data(game, &item, Some(data));
        let Some(base) = resolve_item_base(game, &item.text, &new.base_name, data) else {
            return Ok(item.text);
        };
        let slot = source_slot(game, base);
        let Some(current) = active_item_set_ref(doc)
            .and_then(|set| set.slots.iter().find(|assignment| assignment.name == slot))
            .filter(|assignment| assignment.item_id > 0)
            .and_then(|assignment| find_item_ref(doc, assignment.item_id).ok())
        else {
            return Ok(item.text);
        };
        let current_state = item_craft_state_with_data(game, current, Some(data));
        let migrated = match game {
            Game::Poe1 => {
                crafted_item(game, &item, &poe1_patches(&new, base, &current_state), data)?
            }
            Game::Poe2 => {
                // Tabula Rasa has jewel sockets, not augment sockets.
                if new.name.starts_with("Tabula Rasa") {
                    return Ok(item.text);
                }
                let sanctified = item.text.lines().any(|line| line.trim() == "Sanctified");
                let modifiable = !(new.corrupted || new.mirrored || sanctified);
                let anointed = crafted_item(
                    game,
                    &item,
                    &poe2_patches(&new, &current_state, sanctified),
                    data,
                )?;
                with_augments(anointed, base, current, modifiable, data)?
            }
        };
        Ok(migrated.text)
    }
}
