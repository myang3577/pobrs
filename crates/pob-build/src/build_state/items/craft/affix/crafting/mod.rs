//! Items of the build in the form of the crafting engine ([`pob_craft`]), and back.

mod implicits;
#[cfg(test)]
mod tests;

use std::collections::HashSet;

use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_core::mod_scalability::Roll;
use pob_craft::Crafting;
use pob_craft::item::{CraftItem, Influence, ItemMod, ModKind, Rarity};
use pob_craft::pool::{AffixId, Slot, TagId};
use pob_data_gen::game_data::{AffixSource, AffixType, BaseItemDef, ItemAffixDef};
use pob_poe2::item::{LineFlag, parse_mod_line};

use implicits::TextImplicit;

use super::identity::with_affix_identity;
use super::matching::{MatchedAffix, analyze_existing_mods, roll_count};
use super::pool::{effective_item_tags, parse_item_level, rollable_affix_candidates};
use super::rolls::{DEFAULT_ROLL, affix_roll_count, rolled_affix_lines};
use crate::build_state::items::craft::identity::resolve_item_base;
use crate::build_state::items::craft::source::item_sources;
use crate::build_state::items::craft::text::CraftText;
use crate::build_state::items::craft::{ItemCraftPatch, crafted_item, invalid};
use crate::build_state::items::new_raw_item;
use crate::{BuildError, GameData};

/// Item level of an item whose text does not have it.
const DEFAULT_ITEM_LEVEL: u16 = 100;

/// An item text in the form of the crafting engine.
#[derive(Debug, Clone, PartialEq)]
pub struct CraftedItem {
    /// The item without its values.
    pub item: CraftItem,
    /// The rolls of each modifier of `item` in its tier, from 0 to 1
    /// ([`super::ItemAffixSlot::ranges`]).
    pub rolls: Vec<Vec<f64>>,
    /// Explicit lines that no modifier of the game data has, or whose values are out of its ranges.
    /// The engine does not know them, and they stay on the item.
    pub unmatched: Vec<String>,
}

fn checked_rarity(rarity: &str) -> Result<Rarity, BuildError> {
    match rarity {
        "NORMAL" => Ok(Rarity::Normal),
        "MAGIC" => Ok(Rarity::Magic),
        "RARE" => Ok(Rarity::Rare),
        _ => Err(invalid("only a normal, magic, or rare item can be crafted")),
    }
}

const fn rarity_text(rarity: Rarity) -> &'static str {
    match rarity {
        Rarity::Normal => "NORMAL",
        Rarity::Magic => "MAGIC",
        Rarity::Rare => "RARE",
    }
}

const fn side(affix: &ItemAffixDef) -> Option<Slot> {
    match affix.affix_type {
        AffixType::Prefix => Some(Slot::Prefix),
        AffixType::Suffix => Some(Slot::Suffix),
        _ => None,
    }
}

/// The affix in the text of an item, with its lines.
struct TextAffixes<'a> {
    base: u32,
    affixes: Vec<MatchedAffix<'a>>,
    /// Tag, text, and text position of each modifier line that the matching read.
    lines: Vec<(String, String, usize)>,
    /// Implicit modifiers that a crafting method can add.
    implicits: Vec<TextImplicit<'a>>,
    /// Spawn tags besides those of the base.
    extra_tags: HashSet<String>,
}

impl CraftText {
    fn text_affixes<'a>(
        &self,
        text: &str,
        game_data: &'a GameData,
    ) -> Result<TextAffixes<'a>, BuildError> {
        let (game, data) = (game_data.game, &game_data.data);
        let craft = &self.properties;
        let base = resolve_item_base(game, text, &craft.base_name, game_data)
            .ok_or_else(|| invalid(format!("unknown base item '{}'", craft.base_name)))?;
        let index = data
            .bases
            .iter()
            .position(|other| std::ptr::eq(other, base))
            .and_then(|index| u32::try_from(index).ok())
            .ok_or_else(|| invalid("the base is not in the game data"))?;
        let sources = item_sources(game, base, craft);
        let tags = effective_item_tags(game, base, craft, text, game_data);
        let candidates = rollable_affix_candidates(data, base, &sources, &tags);
        let (lines, starts): (Vec<_>, Vec<_>) = self.affix_match_entries().into_iter().unzip();
        let mut affixes = analyze_existing_mods(&lines, &candidates).affixes;
        affixes.retain(|matched| matched.has_values_of(&lines));
        let lines = lines
            .into_iter()
            .zip(starts)
            .map(|((line, _), start)| (line.tag, line.text, start))
            .collect();
        let extra_tags = tags
            .all
            .difference(&tags.influence)
            .filter(|tag| *tag != "default" && !base.tags.contains(tag))
            .cloned()
            .collect();
        Ok(TextAffixes {
            base: index,
            affixes,
            lines,
            implicits: self.known_implicits(game_data, base, &tags),
            extra_tags,
        })
    }
}

/// Reads the item `text` for the crafting engine.
///
/// # Errors
///
/// Fails when the item is unique or its base is unknown.
pub fn read_crafted_item(
    crafting: &Crafting,
    game_data: &GameData,
    text: &str,
) -> Result<CraftedItem, BuildError> {
    let game = game_data.game;
    let raw = new_raw_item(1, text);
    let editor = CraftText::new(game, &raw, Some(game_data));
    let rarity = checked_rarity(&editor.properties.rarity)?;
    let found = editor.text_affixes(text, game_data)?;
    let mut item = CraftItem::new(
        found.base,
        parse_item_level(text).unwrap_or(DEFAULT_ITEM_LEVEL),
    );
    item.rarity = rarity;
    item.corrupted = editor.properties.corrupted;
    for influence in Influence::ALL {
        let name = influence.name();
        if editor.properties.influences.iter().any(|own| own == name) {
            item.add_influence(influence);
        }
    }
    for implicit in &found.implicits {
        if let Some(affix) = affix_id(game_data, implicit.affix) {
            item.add_implicit(affix);
        }
    }
    let mut tags: Vec<TagId> = found
        .extra_tags
        .iter()
        .filter_map(|tag| crafting.tag(tag))
        .collect();
    tags.sort_unstable();
    item.extra_tags = tags;

    let saved = editor.slot_line_rolls();
    let mut rolls = Vec::new();
    let mut known = HashSet::new();
    for matched in &found.affixes {
        let (Some(slot), Some(affix)) = (side(matched.affix), affix_id(game_data, matched.affix))
        else {
            continue;
        };
        let positions: Vec<usize> = matched
            .lines
            .iter()
            .filter_map(|&line| found.lines.get(line).map(|line| line.2))
            .collect();
        known.extend(matched.lines.iter().copied());
        let has = |flag| {
            let mut lines = positions.iter().map(|&at| editor.text_at(at));
            lines.any(|line| parse_mod_line(line).has(flag))
        };
        // A method can mark a modifier of any table, so the lines come before the table.
        let kind = match matched.affix.source {
            _ if has(LineFlag::Crafted) => ModKind::Crafted,
            _ if has(LineFlag::Desecrated) => ModKind::Desecrated,
            AffixSource::Desecrated => ModKind::Desecrated,
            AffixSource::Master => ModKind::Crafted,
            _ => ModKind::Rolled,
        };
        item.mods.push(ItemMod::Known {
            affix,
            slot,
            kind,
            fractured: matched.fractured || has(LineFlag::Fractured),
        });
        rolls.push(editor.affix_rolls(game, matched, &positions, &saved, &game_data.data));
    }
    let unmatched = found
        .lines
        .iter()
        .enumerate()
        .filter(|(index, (tag, ..))| {
            !known.contains(index)
                && matches!(
                    tag.as_str(),
                    "explicit" | "crafted" | "fractured" | "custom"
                )
        })
        .map(|(_, (_, text, _))| text.clone())
        .collect();
    Ok(CraftedItem {
        item,
        rolls,
        unmatched,
    })
}

fn affix_id(game_data: &GameData, affix: &ItemAffixDef) -> Option<AffixId> {
    let affixes = &game_data.data.item_affixes;
    let index = affixes
        .iter()
        .position(|other| std::ptr::eq(other, affix))?;
    u32::try_from(index).ok().map(AffixId)
}

fn affix_def(game_data: &GameData, id: AffixId) -> Result<&ItemAffixDef, BuildError> {
    game_data
        .data
        .item_affixes
        .get(id.index())
        .ok_or_else(|| invalid("the modifier is not in the game data"))
}

fn base_def<'a>(game_data: &'a GameData, item: &CraftItem) -> Result<&'a BaseItemDef, BuildError> {
    game_data
        .data
        .bases
        .get(item.base as usize)
        .ok_or_else(|| invalid("the base is not in the game data"))
}

/// The number of rolls of the modifier `id` in [`CraftedItem::rolls`]. 0 when the game data does
/// not have it, or when it has no value that rolls.
#[must_use]
pub fn crafted_roll_count(game_data: &GameData, id: AffixId) -> usize {
    affix_def(game_data, id).map_or(0, |affix| {
        let rolls = affix.lines.iter().any(|line| roll_count(line) > 0);
        usize::from(rolls) * affix_roll_count(game_data.game, &affix.lines)
    })
}

/// The lines of the modifier `id` with the values at `rolls` ([`CraftedItem::rolls`]).
#[must_use]
pub fn crafted_mod_lines(game_data: &GameData, id: AffixId, rolls: &[f64]) -> Vec<String> {
    let Ok(affix) = affix_def(game_data, id) else {
        return Vec::new();
    };
    let first = rolls.first().copied().unwrap_or(DEFAULT_ROLL);
    let mut left = rolls.iter().copied();
    affix
        .lines
        .iter()
        .map(|line| {
            let own: Vec<f64> = if rolls.len() <= 1 {
                vec![first; roll_count(line)]
            } else {
                left.by_ref().take(roll_count(line)).collect()
            };
            let scalability = &game_data.data.mod_scalability;
            scalability
                .apply_range(line, Roll::Each(&own), 1.0, 1.0)
                .unwrap_or_else(|| match game_data.game {
                    Game::Poe1 => pob_poe1::item::apply_range(line, Roll::Each(&own), 1.0, None),
                    Game::Poe2 => pob_poe2::item::apply_range(line, first, 1.0),
                })
        })
        .collect()
}

/// The item text `text` with the item level, rarity, influences, and modifiers of `crafted`. Its
/// other lines, such as quality, sockets, and unknown modifiers, stay.
///
/// # Errors
///
/// Fails when `text` cannot be read, or when an unrevealed modifier is on `crafted`.
pub fn write_crafted_item(
    game_data: &GameData,
    text: &str,
    crafted: &CraftedItem,
) -> Result<String, BuildError> {
    let game = game_data.game;
    let item = &crafted.item;
    let bare = without_affixes(game_data, text, item)?;
    let mut raw = crafted_item(
        game,
        &bare,
        &[identity_patch(game_data, &bare, item)],
        game_data,
    )?;
    let mut editor = CraftText::new(game, &raw, Some(game_data));
    if item.rarity == Rarity::Normal {
        editor.clear_affix_identity(base_def(game_data, item)?);
    } else {
        editor.set_properties(
            |line| line.starts_with("Crafted:"),
            ["Crafted: true".to_owned()],
        );
    }
    editor.set_properties(
        |line| line.starts_with("Item Level:"),
        [format!("Item Level: {}", item.item_level)],
    );
    if item.corrupted {
        editor.ensure_corrupted();
    }
    for (index, item_mod) in item.mods.iter().enumerate() {
        let ItemMod::Known {
            affix,
            kind,
            fractured,
            ..
        } = *item_mod
        else {
            return Err(invalid("reveal the hidden modifier first"));
        };
        let affix = affix_def(game_data, affix)?;
        let flag = match (kind, fractured) {
            (ModKind::Rolled, false) => "",
            (ModKind::Rolled, true) => "{fractured}",
            (ModKind::Crafted, false) => "{crafted}",
            (ModKind::Crafted, true) => "{crafted}{fractured}",
            (ModKind::Desecrated, false) => "{desecrated}",
            (ModKind::Desecrated, true) => "{desecrated}{fractured}",
        };
        let rolls = crafted.rolls.get(index).map_or(&[][..], Vec::as_slice);
        let lines = rolled_affix_lines(affix, flag, rolls, &game_data.data)?;
        editor.insert_explicit_lines(None, lines);
    }
    editor.refresh_implicit_header();
    raw = with_affix_identity(
        game,
        editor.finish(game, &raw, Some(game_data)),
        game_data,
        None,
    );
    // The implicit modifiers that stay in the text keep their rolls.
    let editor = CraftText::new(game, &raw, Some(game_data));
    let present: Vec<AffixId> = editor
        .text_affixes(&raw.text, game_data)?
        .implicits
        .iter()
        .filter_map(|implicit| affix_id(game_data, implicit.affix))
        .collect();
    for id in item.implicits.iter().filter(|id| !present.contains(id)) {
        raw = with_implicit(game_data, &raw, affix_def(game_data, *id)?)?;
    }
    Ok(raw.text)
}

/// The item without the affixes that the crafting engine knows, and without its implicit modifiers
/// that `item` does not have.
fn without_affixes(
    game_data: &GameData,
    text: &str,
    item: &CraftItem,
) -> Result<RawItem, BuildError> {
    let game = game_data.game;
    let raw = new_raw_item(1, text);
    let mut editor = CraftText::new(game, &raw, Some(game_data));
    let found = editor.text_affixes(text, game_data)?;
    let positions: Vec<usize> = found
        .affixes
        .iter()
        .flat_map(|matched| &matched.lines)
        .filter_map(|&line| found.lines.get(line).map(|line| line.2))
        .collect();
    for lines in &editor.sources_at(&positions) {
        editor.remove_source(lines);
    }
    let kept = item
        .implicits
        .iter()
        .map(|id| affix_def(game_data, *id))
        .collect::<Result<Vec<_>, _>>()?;
    editor.keep_implicits(game_data, &found.implicits, &kept)?;
    editor.refresh_implicit_header();
    Ok(editor.finish(game, &raw, Some(game_data)))
}

fn identity_patch(game_data: &GameData, raw: &RawItem, item: &CraftItem) -> ItemCraftPatch {
    let own = CraftText::new(game_data.game, raw, Some(game_data)).properties;
    let rarity = rarity_text(item.rarity);
    let new_rare = item.rarity == Rarity::Rare && own.rarity != rarity;
    // `keep_implicits` handles the influences that eldritch modifiers give.
    let (old, eldritch): (Vec<String>, Vec<String>) = own
        .influences
        .into_iter()
        .partition(|name| Influence::ALL.iter().any(|known| known.name() == name));
    let new: Vec<String> = item
        .influences
        .iter()
        .map(|own| own.name().to_owned())
        .collect();
    let changed = old.len() != new.len() || new.iter().any(|name| !old.contains(name));
    ItemCraftPatch {
        rarity: (own.rarity != rarity).then(|| rarity.to_owned()),
        name: new_rare.then(|| format!("Crafted {}", own.base_name)),
        influences: changed.then(|| new.into_iter().chain(eldritch).collect()),
        ..ItemCraftPatch::default()
    }
}

fn with_implicit(
    game_data: &GameData,
    raw: &RawItem,
    affix: &ItemAffixDef,
) -> Result<RawItem, BuildError> {
    let mut editor = CraftText::new(game_data.game, raw, Some(game_data));
    let rivals: Vec<&ItemAffixDef> = game_data
        .data
        .item_affixes
        .iter()
        .filter(|other| other.affix_type == affix.affix_type)
        .collect();
    editor.insert_special(game_data.game, affix, &rivals, Some(&game_data.data))?;
    Ok(editor.finish(game_data.game, raw, Some(game_data)))
}
