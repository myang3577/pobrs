//! Crafts that change the implicit modifiers or the enchantments of an item.

use std::collections::HashSet;

use pob_core::Game;
use pob_data_gen::game_data::{AffixType, GameDataBundle, ItemAffixDef};
use pob_poe2::item::{LineFlag, ModLine, parse_mod_line};

use super::affix_apply::affix_line_prefix;
use super::affix_match::{affix_group_key, groups_of_lines};
use super::text::CraftText;
use super::{ItemCraftPatch, invalid};
use crate::AppError;

/// The line of an item that can have more corruption modifiers than two.
const MODIFIABLE: &str = "Can be modified while Corrupted";

const SCOURGE: &str = "{scourge}";

const ELDRITCH_INFLUENCES: [&str; 2] = ["Searing Exarch", "Eater of Worlds"];

fn is_enchant(line: &ModLine) -> bool {
    line.has(LineFlag::Enchant) || line.has(LineFlag::Crafted)
}

fn is_anoint(line: &ModLine) -> bool {
    line.line.starts_with("Allocates ")
}

fn is_modifiable(line: &ModLine) -> bool {
    line.line.eq_ignore_ascii_case(MODIFIABLE)
}

/// True for the lines that the first corruption replaces: the implicit modifiers in `PoE` 1, and
/// the corruption enchantments in `PoE` 2.
fn is_corruption_target(game: Game, text: &str, line: &ModLine) -> bool {
    match game {
        Game::Poe1 => !is_enchant(line) && !is_modifiable(line) && !text.contains(SCOURGE),
        Game::Poe2 => line.has(LineFlag::Enchant) && !is_anoint(line),
    }
}

/// Returns an error when `affix` is one modifier too many, or when its group is on the item.
fn check_room(
    affix: &ItemAffixDef,
    groups: &HashSet<&str>,
    count: usize,
    max: usize,
    kind: &str,
) -> Result<(), AppError> {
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
    ) -> Result<(), AppError> {
        let flag = match affix.affix_type {
            AffixType::Corrupted => {
                self.prepare_corruption(game, affix, rivals, data)?;
                if game == Game::Poe2 { "{enchant}" } else { "" }
            }
            AffixType::ScourgeUpside | AffixType::ScourgeDownside => {
                self.prepare_scourge(game, affix, rivals, data)?;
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
            AffixType::Enchant => {
                self.remove_enchants();
                "{crafted}"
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
        data: Option<&GameDataBundle>,
    ) -> Result<(), AppError> {
        let lines = if self.properties.corrupted {
            self.implicit_lines(|text, line| is_corruption_target(game, text, line))
        } else {
            Vec::new()
        };
        let groups = groups_of_lines(&lines, rivals);
        if groups.is_empty() {
            self.remove_implicit_lines(|text, line| is_corruption_target(game, text, line));
            return self.corrupt(game, data);
        }
        let max = self.max_corruptions(game);
        check_room(affix, &groups, lines.len(), max, "corruption")
    }

    /// Most corruption modifiers of the item. A double corruption gives two.
    fn max_corruptions(&self, game: Game) -> usize {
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
        game: Game,
        affix: &ItemAffixDef,
        rivals: &[&ItemAffixDef],
        data: Option<&GameDataBundle>,
    ) -> Result<(), AppError> {
        let lines = self.implicit_lines(|text, _| text.contains(SCOURGE));
        let groups = groups_of_lines(&lines, rivals);
        let unique = matches!(self.properties.rarity.as_str(), "UNIQUE" | "RELIC");
        let max = if affix.affix_type == AffixType::ScourgeUpside || unique {
            2
        } else {
            1
        };
        check_room(affix, &groups, groups.len(), max, "Scourge")?;
        self.corrupt(game, data)
    }

    fn corrupt(&mut self, game: Game, data: Option<&GameDataBundle>) -> Result<(), AppError> {
        if self.properties.corrupted {
            return Ok(());
        }
        let patch = ItemCraftPatch {
            corrupted: Some(true),
            ..ItemCraftPatch::default()
        };
        self.edit_properties(game, &patch, data)
    }

    /// Removes the implicit modifier with the same `flag` and adds the influence of the flag.
    fn prepare_eldritch(
        &mut self,
        game: Game,
        flag: &str,
        influence: &str,
        data: Option<&GameDataBundle>,
    ) -> Result<(), AppError> {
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

    /// Removes the enchantments, unless the item can have more than one.
    fn remove_enchants(&mut self) {
        let text = self.current_text().to_lowercase();
        let more = text.contains("can have a second enchantment modifier")
            || text.contains("additional enchantment modifiers");
        if !more {
            self.remove_implicit_lines(|_, line| is_enchant(line));
        }
    }

    /// The lines before the explicit modifiers that `is_target` accepts, without runes.
    fn implicit_lines(&self, is_target: impl Fn(&str, &ModLine) -> bool) -> Vec<ModLine> {
        self.implicit_texts()
            .map(|text| (text, parse_mod_line(text)))
            .filter(|(text, line)| !line.has(LineFlag::Rune) && is_target(text, line))
            .map(|(_, line)| line)
            .collect()
    }

    fn remove_implicit_lines(&mut self, is_target: impl Fn(&str, &ModLine) -> bool) {
        self.remove_implicits(|text| {
            let line = parse_mod_line(text);
            !line.has(LineFlag::Rune) && is_target(text, &line)
        });
    }
}
