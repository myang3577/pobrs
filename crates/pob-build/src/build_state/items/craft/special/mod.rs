//! Crafts that change the implicit modifiers, enchantments, or corruption of an item.

mod corrupt;
mod enchant;
mod implicit;
#[cfg(test)]
mod tests;

pub use corrupt::{
    CorruptItemRequest, CorruptModOption, CorruptMode, CorruptRollRangeEdit, CorruptRollRangeLine,
    CorruptSourceOptions, ItemCorruptOptions,
};
pub use enchant::{
    EnchantmentSkillGroup, EnchantmentSourceEntry, ItemEnchantmentCatalog, base_enchantments,
};
pub use implicit::{
    AddImplicitRequest, ImplicitGroupOption, ImplicitModOption, ImplicitSourceId,
    ImplicitSourceOptions, ItemImplicitOptions,
};

use std::collections::HashSet;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::game_data::{AffixType, BaseItemDef, GameDataBundle, ItemAffixDef};
use pob_poe2::item::{LineFlag, ModLine, parse_mod_line};

use super::affix::affix_line_prefix;
use super::affix::matching::{affix_group_key, groups_of_lines};
use super::affix::pool::{EffectiveItemTags, effective_item_tags};
use super::affix::{ItemAffixPreviews, comparison_slot};
use super::identity::resolve_item_base;
use super::text::CraftText;
use super::{ItemCraftPatch, invalid};
use crate::build_state::items::display::build_item_id;
use crate::{BuildError, BuildState};

/// The line of an item that can have more corruption modifiers than two.
pub(super) const MODIFIABLE: &str = "Can be modified while Corrupted";

pub(super) const SCOURGE: &str = "{scourge}";

pub(super) const ELDRITCH_INFLUENCES: [&str; 2] = ["Searing Exarch", "Eater of Worlds"];

pub(super) fn is_enchant(line: &ModLine) -> bool {
    line.has(LineFlag::Enchant) || line.has(LineFlag::Crafted)
}

pub(super) fn is_anoint(line: &ModLine) -> bool {
    line.line.starts_with("Allocates ")
}

pub(super) fn is_modifiable(line: &ModLine) -> bool {
    line.line.eq_ignore_ascii_case(MODIFIABLE)
}

/// True for the lines that the first corruption replaces: the implicit modifiers in `PoE` 1, and
/// the corruption enchantments in `PoE` 2.
pub(super) fn is_corruption_target(game: Game, text: &str, line: &ModLine) -> bool {
    match game {
        Game::Poe1 => !is_enchant(line) && !is_modifiable(line) && !text.contains(SCOURGE),
        Game::Poe2 => line.has(LineFlag::Enchant) && !is_anoint(line),
    }
}

pub(super) fn resolve_base_and_tags<'a>(
    game: Game,
    raw: &RawItem,
    editor: &CraftText,
    game_data: &'a crate::GameData,
) -> Result<(&'a BaseItemDef, EffectiveItemTags), BuildError> {
    let craft = &editor.properties;
    let base = resolve_item_base(game, &raw.text, &craft.base_name, game_data)
        .ok_or_else(|| invalid(format!("unknown base item '{}'", craft.base_name)))?;
    let tags = effective_item_tags(game, base, craft, &raw.text, game_data);
    Ok((base, tags))
}

pub(super) fn format_mod_with_tags(tags: &[String], flag: &str, line: &str) -> String {
    let prefix = if tags.is_empty() {
        String::new()
    } else {
        format!("{{tags:{}}}", tags.join(","))
    };
    format!("{prefix}{flag}{line}")
}

pub(super) fn apply_item_edit(
    state: &mut BuildState,
    item_id: u32,
    transform: impl FnOnce(&BuildDocument, &crate::GameData, &RawItem) -> Result<RawItem, BuildError>,
) -> Result<(), BuildError> {
    state.recorded(|build_state| {
        let (doc, game_data, raw) = build_state.item_and_data(item_id)?;
        let updated = transform(doc, game_data, raw)?;
        *crate::build_state::items::display::edited_item_mut(build_state, item_id)? = updated;
        Ok(())
    })
}

pub(super) fn build_mod_previews<T>(
    state: &BuildState,
    item_id: u32,
    entries: &[T],
    render: impl Fn(&BuildDocument, &crate::GameData, &RawItem, &T) -> Option<String>,
) -> Result<ItemAffixPreviews, BuildError> {
    let (doc, game_data, raw) = state.item_and_data(item_id)?;
    let comp_slot = comparison_slot(
        state,
        doc,
        build_item_id(state, item_id),
        raw,
        &game_data.data,
    );
    let texts = entries
        .iter()
        .map(|entry| render(doc, game_data, raw, entry))
        .collect();
    Ok(ItemAffixPreviews {
        slot: comp_slot,
        base: raw.text.clone(),
        texts,
    })
}

/// Returns an error when `affix` is one modifier too many, or when its group is on the item.
fn check_room(
    affix: &ItemAffixDef,
    groups: &HashSet<&str>,
    count: usize,
    max: usize,
    kind: &str,
) -> Result<(), BuildError> {
    let group = affix_group_key(affix);
    if groups.contains(group) {
        return Err(invalid(format!(
            "the item already has a {kind} modifier in group '{group}'"
        )));
    }
    if count >= max {
        return Err(invalid(format!(
            "the item already has {max} {kind} modifiers"
        )));
    }
    Ok(())
}

impl CraftText {
    /// Adds an affix that is not a prefix or a suffix. `rivals` are the modifiers of the same type
    /// that the base can have.
    pub(super) fn insert_special(
        &mut self,
        game: Game,
        affix: &ItemAffixDef,
        rivals: &[&ItemAffixDef],
        data: Option<&GameDataBundle>,
    ) -> Result<(), BuildError> {
        let flag = match affix.affix_type {
            AffixType::Corrupted => {
                self.prepare_corruption(game, affix, rivals)?;
                if game == Game::Poe2 { "{enchant}" } else { "" }
            }
            AffixType::ScourgeUpside | AffixType::ScourgeDownside => {
                self.prepare_scourge(affix, rivals)?;
                SCOURGE
            }
            AffixType::Exarch => {
                self.prepare_eldritch(game, "{exarch}", ELDRITCH_INFLUENCES[0], data)?;
                "{exarch}"
            }
            AffixType::Eater => {
                self.prepare_eldritch(game, "{eater}", ELDRITCH_INFLUENCES[1], data)?;
                "{eater}"
            }
            AffixType::Synthesis => "{synthesis}",
            AffixType::Implicit => "{implicit}",
            AffixType::Prefix | AffixType::Suffix => {
                return Err(invalid("a prefix or suffix is not an implicit modifier"));
            }
        };
        let prefix = affix_line_prefix(affix, flag);
        for line in &affix.lines {
            self.insert_mod(format!("{prefix}{line}"), true);
        }
        self.refresh_implicit_header();
        Ok(())
    }

    /// Corrupts the item. The first corruption modifier replaces the implicit modifiers in `PoE` 1
    /// and the corruption enchantments in `PoE` 2.
    fn prepare_corruption(
        &mut self,
        game: Game,
        affix: &ItemAffixDef,
        rivals: &[&ItemAffixDef],
    ) -> Result<(), BuildError> {
        let lines = if self.properties.corrupted {
            self.implicit_lines(|text, line| is_corruption_target(game, text, line))
        } else {
            Vec::new()
        };
        let groups = groups_of_lines(&lines, rivals);
        if groups.is_empty() {
            self.remove_implicit_lines(|text, line| is_corruption_target(game, text, line));
            self.ensure_corrupted();
            return Ok(());
        }
        let max = self.max_corruptions(game);
        check_room(affix, &groups, lines.len(), max, "corruption")?;
        self.ensure_corrupted();
        Ok(())
    }

    /// Most corruption modifiers of the item. A double corruption gives two.
    pub(super) fn max_corruptions(&self, game: Game) -> usize {
        let has_line = |text: &str| is_modifiable(&parse_mod_line(text));
        match game {
            Game::Poe2 if self.properties.name == "Glimpse of Chaos" => 8,
            Game::Poe1 if self.implicit_texts().any(has_line) => 4,
            Game::Poe1 if self.current_text().lines().any(has_line) => 5,
            Game::Poe1 | Game::Poe2 => 2,
        }
    }

    /// Corrupts the item, and checks the limits of its Scourge modifiers.
    fn prepare_scourge(
        &mut self,
        affix: &ItemAffixDef,
        rivals: &[&ItemAffixDef],
    ) -> Result<(), BuildError> {
        let lines = self.implicit_lines(|text, _| text.contains(SCOURGE));
        let groups = groups_of_lines(&lines, rivals);
        let unique = matches!(self.properties.rarity.as_str(), "UNIQUE" | "RELIC");
        let max = if affix.affix_type == AffixType::ScourgeUpside || unique {
            2
        } else {
            1
        };
        check_room(affix, &groups, groups.len(), max, "Scourge")?;
        self.ensure_corrupted();
        Ok(())
    }

    /// Removes the implicit modifier with the same `flag` and adds the influence of the flag.
    fn prepare_eldritch(
        &mut self,
        game: Game,
        flag: &str,
        influence: &str,
        data: Option<&GameDataBundle>,
    ) -> Result<(), BuildError> {
        let mut influences = self.properties.influences.clone();
        if influences
            .iter()
            .any(|name| !ELDRITCH_INFLUENCES.contains(&name.as_str()))
        {
            return Err(invalid(
                "an item with another influence cannot have eldritch implicit modifiers",
            ));
        }
        self.remove_implicit_lines(|text, _| text.contains(flag));
        if influences.iter().any(|name| name == influence) {
            return Ok(());
        }
        influences.push(influence.to_owned());
        let patch = ItemCraftPatch {
            influences: Some(influences),
            ..ItemCraftPatch::default()
        };
        self.edit_properties(game, &patch, data)
    }

    /// The lines before the explicit modifiers that `is_target` accepts, without runes.
    pub(super) fn implicit_lines(
        &self,
        is_target: impl Fn(&str, &ModLine) -> bool,
    ) -> Vec<ModLine> {
        self.implicit_texts()
            .map(|text| (text, parse_mod_line(text)))
            .filter(|(text, line)| !line.has(LineFlag::Rune) && is_target(text, line))
            .map(|(_, line)| line)
            .collect()
    }

    pub(super) fn remove_implicit_lines(&mut self, is_target: impl Fn(&str, &ModLine) -> bool) {
        self.remove_implicits(|text| {
            let line = parse_mod_line(text);
            !line.has(LineFlag::Rune) && is_target(text, &line)
        });
    }
}
