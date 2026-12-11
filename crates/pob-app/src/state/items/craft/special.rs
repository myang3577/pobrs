//! Crafts that change the implicit modifiers or the enchantments of an item.

use pob_core::Game;
use pob_data_gen::game_data::{AffixType, GameDataBundle, ItemAffixDef};
use pob_poe2::item::{LineFlag, ModLine, parse_mod_line};

use super::affix_apply::affix_line_prefix;
use super::affix_match::{affix_group_key, groups_of_lines};
use super::text::CraftText;
use super::{ItemCraftPatch, invalid};
use crate::AppError;

/// Most corruption modifiers of an item. A double corruption gives two.
const MAX_CORRUPTIONS: usize = 2;

const ELDRITCH_INFLUENCES: [&str; 2] = ["Searing Exarch", "Eater of Worlds"];

fn is_enchant(line: &ModLine) -> bool {
    line.has(LineFlag::Enchant) || line.has(LineFlag::Crafted)
}

fn is_anoint(line: &ModLine) -> bool {
    line.line.starts_with("Allocates ")
}

impl CraftText {
    /// Adds an affix that is not a prefix or a suffix. `corruptions` are the corruption modifiers
    /// of the base.
    pub(super) fn insert_special(
        &mut self,
        game: Game,
        affix: &ItemAffixDef,
        corruptions: &[&ItemAffixDef],
        data: Option<&GameDataBundle>,
    ) -> Result<(), AppError> {
        let flag = match affix.affix_type {
            AffixType::Corrupted => {
                self.prepare_corruption(game, affix, corruptions, data)?;
                if game == Game::Poe2 { "{enchant}" } else { "" }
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

    /// Corrupts the item. The first corruption replaces the implicit modifiers in `PoE` 1 and the
    /// corruption enchantments in `PoE` 2.
    fn prepare_corruption(
        &mut self,
        game: Game,
        affix: &ItemAffixDef,
        corruptions: &[&ItemAffixDef],
        data: Option<&GameDataBundle>,
    ) -> Result<(), AppError> {
        let is_target = |line: &ModLine| match game {
            Game::Poe1 => !is_enchant(line),
            Game::Poe2 => line.has(LineFlag::Enchant) && !is_anoint(line),
        };
        if self.properties.corrupted {
            let mut lines = self.implicit_lines();
            lines.retain(is_target);
            if lines.len() >= MAX_CORRUPTIONS {
                return Err(invalid(format!(
                    "the item already has {MAX_CORRUPTIONS} corruption modifiers"
                )));
            }
            let group = affix_group_key(affix);
            if groups_of_lines(&lines, corruptions).contains(group) {
                return Err(invalid(format!(
                    "the item already has a corruption modifier in group '{group}'"
                )));
            }
            return Ok(());
        }
        self.remove_implicit_lines(|_, line| is_target(line));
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

    /// The lines before the explicit modifiers, without runes.
    fn implicit_lines(&self) -> Vec<ModLine> {
        self.implicit_texts()
            .map(parse_mod_line)
            .filter(|line| !line.has(LineFlag::Rune))
            .collect()
    }

    fn remove_implicit_lines(&mut self, is_target: impl Fn(&str, &ModLine) -> bool) {
        self.remove_implicits(|text| {
            let line = parse_mod_line(text);
            !line.has(LineFlag::Rune) && is_target(text, &line)
        });
    }
}
