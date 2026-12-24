//! The rolls of the affix slots of a crafted item. A `PoE` 2 affix whose values roll separately
//! has one roll for each of them. The item keeps those rolls on the `Prefix:` or `Suffix:` line of
//! the affix as `{range:r1,r2,...}`, as upstream `ItemClass:BuildRaw` writes them and
//! `ItemClass:ParseRaw` reads them.

use std::collections::HashMap;

use pob_core::Game;
use pob_core::mod_scalability::Roll;
use pob_data_gen::game_data::{GameDataBundle, ItemAffixDef};

use super::apply::affix_line_prefix;
use super::matching::{MatchedAffix, line_roll, line_rolls, roll_count};
use crate::BuildError;
use crate::build_state::items::controls::rewrite::format_range_value;
use crate::build_state::items::craft::invalid;
use crate::build_state::items::craft::text::CraftText;

/// The roll of an affix whose lines keep their ranges, as upstream `main.defaultItemAffixQuality`.
pub(super) const DEFAULT_ROLL: f64 = 0.5;

/// The rolls of an affix with `lines`: one for each value that rolls of a `PoE` 2 affix with more
/// than one, else one for all of its values (upstream `itemLib.getModLineRanges`).
pub(super) fn affix_roll_count(game: Game, lines: &[String]) -> usize {
    let count = value_count(lines);
    if game == Game::Poe2 && count > 1 {
        count
    } else {
        1
    }
}

/// The number of values of an affix with `lines` that roll.
pub(super) fn value_count(lines: &[String]) -> usize {
    lines.iter().map(|line| roll_count(line)).sum()
}

/// `line` with the values at `rolls`, one for each of its values that roll. `None` when the game
/// data cannot roll the line.
pub(super) fn line_with_values(
    game: Game,
    line: &str,
    rolls: &[f64],
    data: &GameDataBundle,
) -> Option<String> {
    let rolls = Roll::Each(rolls);
    let rolled = data.mod_scalability.apply_range(line, rolls, 1.0, 1.0);
    rolled.or_else(|| {
        (game == Game::Poe1).then(|| pob_poe1::item::apply_range(line, rolls, 1.0, None))
    })
}

/// Whether `rolls` differ, so that each value takes its own roll.
pub(super) fn separate(rolls: &[f64]) -> bool {
    rolls
        .split_first()
        .is_some_and(|(first, rest)| rest.iter().any(|roll| (roll - first).abs() > f64::EPSILON))
}

/// The `{range:r1,r2,...}` of an affix slot line whose values roll separately.
pub(super) fn rolls_spec(rolls: &[f64]) -> String {
    let rolls: Vec<String> = rolls.iter().copied().map(format_range_value).collect();
    format!("{{range:{}}}", rolls.join(","))
}

/// `line` at `rolls`, one for each of its values that roll. A line whose values have one roll
/// keeps its ranges and has that roll as `{range:...}`. Values that roll separately take their
/// rolled values (upstream `itemLib.applyRange` with a list of ranges).
///
/// # Errors
///
/// Fails when the values roll separately but the game data cannot roll `line`.
fn rolled_line(
    game: Game,
    line: &str,
    rolls: &[f64],
    first: f64,
    data: &GameDataBundle,
) -> Result<String, BuildError> {
    if !separate(rolls) {
        let roll = rolls.first().copied().unwrap_or(first);
        return Ok(format!("{{range:{}}}{line}", format_range_value(roll)));
    }
    line_with_values(game, line, rolls, data)
        .ok_or_else(|| invalid(format!("the game data cannot roll each value of '{line}'")))
}

/// The item lines of `affix` with `rolls` and the line tag `flag`. One roll applies to every value.
///
/// # Errors
///
/// Fails when the values roll separately but the game data cannot roll a line.
pub(super) fn rolled_affix_lines(
    game: Game,
    affix: &ItemAffixDef,
    flag: &str,
    rolls: &[f64],
    data: &GameDataBundle,
) -> Result<Vec<String>, BuildError> {
    let first = rolls.first().copied().unwrap_or(DEFAULT_ROLL);
    let prefix = affix_line_prefix(affix, flag);
    let mut left = rolls.iter().copied();
    affix
        .lines
        .iter()
        .map(|line| {
            let line_rolls: Vec<f64> = if rolls.len() <= 1 {
                vec![first; roll_count(line)]
            } else {
                left.by_ref().take(roll_count(line)).collect()
            };
            let rolled = rolled_line(game, line, &line_rolls, first, data)?;
            Ok(format!("{prefix}{rolled}"))
        })
        .collect()
}

/// The rolls of each `Prefix:` and `Suffix:` line of `text` with more than one roll, by affix id.
fn slot_line_rolls(text: &str) -> HashMap<&str, Vec<f64>> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let spec = line
                .strip_prefix("Prefix:")
                .or_else(|| line.strip_prefix("Suffix:"))?;
            let (_, rest) = spec.split_once("{range:")?;
            let (rolls, id) = rest.split_once('}')?;
            let rolls: Vec<f64> = rolls
                .split(',')
                .map(|roll| roll.trim().parse().ok())
                .collect::<Option<_>>()?;
            (rolls.len() > 1).then_some((id.trim(), rolls))
        })
        .collect()
}

/// An affix in the text of an item.
pub(super) struct AffixText<'a> {
    pub(super) matched: &'a MatchedAffix<'a>,
    /// The text positions of its lines.
    pub(super) positions: Vec<usize>,
    /// The rolls of the slot lines of the item ([`CraftText::slot_line_rolls`]).
    pub(super) saved: &'a HashMap<String, Vec<f64>>,
}

impl CraftText {
    /// The rolls of the slot lines of the item, by affix id.
    pub(super) fn slot_line_rolls(&self) -> HashMap<String, Vec<f64>> {
        slot_line_rolls(&self.current_text())
            .into_iter()
            .map(|(id, rolls)| (id.to_owned(), rolls))
            .collect()
    }

    /// The rolls of the affix of `text` ([`affix_roll_count`]).
    pub(super) fn affix_rolls(
        &self,
        game: Game,
        text: &AffixText<'_>,
        data: &GameDataBundle,
    ) -> Vec<f64> {
        let lines = &text.matched.affix.lines;
        let count = affix_roll_count(game, lines);
        if count == 1 {
            return vec![
                lines
                    .iter()
                    .zip(&text.positions)
                    .find_map(|(line, &position)| line_roll(self.text_at(position), line))
                    .unwrap_or(DEFAULT_ROLL),
            ];
        }
        self.value_rolls(game, text, data)
    }

    /// A roll for each value of the affix of `text` that rolls ([`value_count`]). The rolls of its
    /// slot line count when they give the values of its lines, else the rolls come from where the
    /// values sit in their ranges.
    pub(super) fn value_rolls(
        &self,
        game: Game,
        text: &AffixText<'_>,
        data: &GameDataBundle,
    ) -> Vec<f64> {
        let lines = &text.matched.affix.lines;
        let text_rolls: Vec<Vec<f64>> = lines
            .iter()
            .zip(&text.positions)
            .map(|(line, &position)| {
                line_rolls(self.text_at(position), line)
                    .into_iter()
                    .map(|roll| roll.unwrap_or(DEFAULT_ROLL))
                    .collect()
            })
            .collect();
        let give_values = |rolls: &[f64]| {
            let mut rolls = rolls.iter().copied();
            lines.iter().zip(&text_rolls).all(|(line, text_rolls)| {
                if text_rolls.is_empty() {
                    return true;
                }
                let line_rolls: Vec<f64> = rolls.by_ref().take(text_rolls.len()).collect();
                let rolled = |rolls: &[f64]| line_with_values(game, line, rolls, data);
                rolled(&line_rolls).is_some_and(|values| Some(values) == rolled(text_rolls))
            })
        };
        text.saved
            .get(&text.matched.affix.id)
            .filter(|rolls| rolls.len() == value_count(lines) && give_values(rolls))
            .cloned()
            .unwrap_or_else(|| text_rolls.concat())
    }
}
