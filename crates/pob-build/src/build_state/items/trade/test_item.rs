//! The item that tests the value of each mod: a rare item of the base of the slot with one mod
//! line (`TradeQueryGenerator:GenerateModWeights`).

use pob_core::Game;

use super::data::QueryMod;

/// Where in its range the tested value of a mod is (`defaultItemAffixQuality`).
const AFFIX_QUALITY: f64 = 0.5;

/// The base of the test item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TestBase {
    /// Name of the base item.
    pub(super) name: String,
    /// The `Radius: Small` line of a radius jewel (`PoE` 2).
    pub(super) radius: bool,
}

impl TestBase {
    /// The base of the item in the slot, or the base that upstream tests an empty slot with.
    pub(super) fn of(game: Game, current: Option<&str>, radius_jewel: bool) -> Self {
        if radius_jewel {
            return Self {
                name: "Time-Lost Sapphire".to_owned(),
                radius: true,
            };
        }
        let fallback = match game {
            Game::Poe1 => "Unset Amulet",
            Game::Poe2 => "Diamond",
        };
        Self {
            name: current.unwrap_or(fallback).to_owned(),
            radius: false,
        }
    }

    /// The text of a rare item of the base with `lines` as its explicit mods.
    pub(super) fn item_text<'a>(&self, lines: impl IntoIterator<Item = &'a str>) -> String {
        let mut text = format!("Rarity: RARE\nStat Tester\n{}\n", self.name);
        if self.radius {
            text.push_str("Radius: Small\n");
        }
        text.push_str("Implicits: 0");
        for line in lines {
            text.push('\n');
            text.push_str(line);
        }
        text
    }
}

/// The tested value of a mod with the range `[min, max]`: the middle of the range, rounded up.
pub(super) fn tested_value([min, max]: [f64; 2]) -> f64 {
    ((max - min) * AFFIX_QUALITY + min).ceil()
}

/// Swaps a word for its opposite, such as `increased` for `reduced` (`swapInverse` of the `PoE`
/// 2 generator).
fn swap_inverse(line: &str) -> String {
    for (word, opposite) in [
        (" increased", " reduced"),
        (" reduced", " increased"),
        (" more", " less"),
        (" less", " more"),
    ] {
        if line.contains(word.trim_start()) {
            return line.replace(word, opposite);
        }
    }
    let expires = |speed: &str| line.contains("expires ") && line.contains(speed);
    if expires(" slower") {
        return line.replace(" slower", " faster");
    }
    if expires(" faster") {
        return line.replace(" faster", " slower");
    }
    line.to_owned()
}

/// Whether `value` is `target`. Tested values are whole numbers.
fn is(value: f64, target: f64) -> bool {
    (value - target).abs() < f64::EPSILON
}

/// Formats a whole tested value.
fn whole(value: f64) -> String {
    format!("{value:.0}")
}

/// The mod line of `query_mod` with `value` (`PoE` 1).
fn poe1_line(query_mod: &QueryMod, value: f64) -> String {
    let line = match (&query_mod.override_singular, &query_mod.override_line) {
        (Some(singular), _) if is(value, 1.0) => singular,
        (_, Some(line)) => line,
        _ => &query_mod.text,
    };
    let sign = query_mod.sign.as_deref().unwrap_or_default();
    line.replace('#', &format!("{sign}{}", whole(value)))
}

/// The mod line of `query_mod` with `value` (`PoE` 2).
fn poe2_line(query_mod: &QueryMod, value: f64) -> String {
    let one = is(value.abs(), 1.0);
    let line = match (
        &query_mod.override_singular,
        &query_mod.override_plural,
        &query_mod.override_line,
    ) {
        (Some(singular), _, _) if one => singular.clone(),
        (_, Some(plural), _) if !one => plural.clone(),
        (_, _, Some(line)) => line.clone(),
        _ => query_mod.text.clone(),
    };
    let (line, value) = if query_mod.invert_on_negative && value < 0.0 {
        (swap_inverse(&line), -value)
    } else {
        (line, value)
    };
    let number = whole(value);
    let line = if line.contains("+#") && value >= 0.0 {
        line.replace('#', &number)
    } else if query_mod.use_positive_sign && value >= 0.0 {
        line.replace('#', &format!("+{number}"))
    } else {
        line.replace("+#", &number).replace('#', &number)
    };
    // The parser does not read the `(Local)` marker of the trade site.
    line.replace("(Local)", "").trim_end().to_owned()
}

/// The mod line that tests `query_mod` at the middle of its `range`.
pub(super) fn test_line(game: Game, query_mod: &QueryMod, range: [f64; 2]) -> String {
    let value = tested_value(range);
    match game {
        Game::Poe1 => poe1_line(query_mod, value),
        Game::Poe2 => poe2_line(query_mod, value),
    }
}

#[cfg(test)]
mod tests;
