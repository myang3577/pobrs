//! `Name: value` spec lines of item text.

/// Splits a spec line into name and value (`parseItemSpec` upstream).
///
/// The name holds letters, spaces, and parentheses. `Requires Level 5` splits as
/// `("Requires Level", "5")`.
#[must_use]
pub fn parse_spec(line: &str) -> Option<(&str, &str)> {
    if let Some((name, value)) = line.split_once(':')
        && !value.trim().is_empty()
        && ["Has Alt Variant", "Alt Variant", "Selected Alt Variant"]
            .iter()
            .any(|prefix| {
                name.strip_prefix(prefix)
                    .is_some_and(|suffix| matches!(suffix, "" | " 2" | " 3" | " 4" | " 5"))
            })
    {
        return Some((name, value.trim()));
    }
    let is_name_char = |c: char| c.is_ascii_alphabetic() || matches!(c, ' ' | '(' | ')');
    if let Some((name, value)) = line.split_once(": ")
        && !name.is_empty()
        && name.chars().all(|c| is_name_char(c) || c == ':')
        && !name.trim_end_matches(':').contains(':')
        && !value.is_empty()
    {
        // `Class:: Witch` is a legacy spelling of `Requires Class`.
        let name = name.trim_end_matches(':');
        return Some((
            if name == "Class" {
                "Requires Class"
            } else {
                name
            },
            value,
        ));
    }
    let rest = line.strip_prefix("Requires ")?;
    let (word, value) = rest.split_once(' ')?;
    (!word.is_empty() && word.chars().all(|c| c.is_ascii_alphabetic()) && !value.is_empty())
        .then(|| line.split_at("Requires ".len() + word.len()))
        .map(|(name, value)| (name, value.trim_start()))
}

/// Parses the leading number of a value, such as `+20% (augmented)` (`specToNumber` upstream).
#[must_use]
pub fn spec_number(value: &str) -> Option<f64> {
    let value = value.trim_start_matches('+');
    let end = value
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .unwrap_or(value.len());
    value.get(..end)?.parse().ok()
}

use super::{Affix, Requirements};

/// Default affix roll position when a `Prefix:` or `Suffix:` line has none.
const DEFAULT_AFFIX_RANGE: f64 = 0.5;

/// Truncates a spec number to `u32`. Negative and huge values become 0 or `u32::MAX`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "saturating cast of a parsed spec value"
)]
pub(super) const fn to_u32(value: f64) -> u32 {
    value as u32
}

pub(super) const fn to_usize(value: f64) -> usize {
    to_u32(value) as usize
}

pub(super) fn spec_to_id(value: &str) -> Option<u32> {
    spec_number(value).map(to_u32)
}

pub(super) fn to_u32_or_zero(value: &str) -> u32 {
    spec_number(value).map_or(0, to_u32)
}

/// Parses requirement text such as `Level 52, 65 (augmented) Str, Dex 20`.
pub(super) fn parse_requirements(text: &str, req: &mut Requirements) {
    for part in text.split(',') {
        let words: Vec<&str> = part
            .split_whitespace()
            .filter(|w| !w.starts_with('('))
            .collect();
        let number = words
            .iter()
            .find_map(|w| w.parse::<f64>().ok())
            .map_or(0, to_u32);
        for word in &words {
            match *word {
                "Level" => req.level = number,
                "Str" => req.strength = number,
                "Dex" => req.dexterity = number,
                "Int" => req.intelligence = number,
                _ => {}
            }
        }
    }
}

/// Parses a `Prefix:` or `Suffix:` value such as `{fractured}{range:0.5}IncreasedLife3`.
pub(super) fn parse_affix(mut value: &str) -> Affix {
    let mut fractured = false;
    let mut desecrated = false;
    let mut crafted = false;
    loop {
        if let Some(rest) = value.strip_prefix("{fractured}") {
            fractured = true;
            value = rest;
        } else if let Some(rest) = value.strip_prefix("{desecrated}") {
            desecrated = true;
            value = rest;
        } else if let Some(rest) = value.strip_prefix("{crafted}") {
            crafted = true;
            value = rest;
        } else {
            break;
        }
    }
    let (ranges, mod_id) = value
        .strip_prefix("{range:")
        .and_then(|rest| rest.split_once('}'))
        .map_or((Vec::new(), value), |(range, id)| {
            let parsed: Vec<f64> = range
                .split(',')
                .filter_map(|r| r.trim().parse().ok())
                .collect();
            (parsed, id)
        });
    let range = ranges
        .first()
        .copied()
        .or((mod_id != "None").then_some(DEFAULT_AFFIX_RANGE));
    Affix {
        mod_id: mod_id.to_owned(),
        range,
        ranges,
        fractured,
        desecrated,
        crafted,
    }
}

/// Parses every `min-max` pair of a damage value such as `10-20 (augmented), 5-9`.
#[must_use]
pub fn spec_damage_pairs(value: &str) -> Vec<(f64, f64)> {
    value
        .split(',')
        .filter_map(|part| {
            let (min, rest) = part.trim().split_once('-')?;
            Some((spec_number(min)?, spec_number(rest)?))
        })
        .collect()
}
