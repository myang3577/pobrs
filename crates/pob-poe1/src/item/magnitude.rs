//! Modifier magnitude lines such as "50% increased Suffix Modifier magnitudes"
//! (`Item.lua:1218-1320` collects them, `Item.lua:1415-1480` applies them).

use super::parse::Parser;
use super::tools::{DEFAULT_ITEM_AFFIX_QUALITY, RangeInput, apply_range};
use super::types::{ItemModLine, ParsedItem};

/// Which lines a magnitude line scales.
#[derive(Debug, Clone, PartialEq)]
struct Magnitude {
    /// Tags that a line needs, all of them.
    tags: Vec<String>,
    /// Tags of which a line needs at least one.
    any_tags: Vec<&'static str>,
    /// Change of the value scalar, in percent.
    quality: f64,
    /// Multiplier of the value scalar ("are doubled").
    multiplier: Option<f64>,
    /// `implicit`, `explicit`, or `enchant`. Absent for all three.
    mod_type: Option<String>,
}

const MAGNITUDES: &str = " modifier magnitudes";

/// Maps tag words that differ from the mod tag names.
fn tag_word(word: &str) -> &str {
    match word {
        "defence" => "defences",
        "enchantment" => "enchant",
        other => other,
    }
}

/// `(%d+)%% (increased|reduced) ?([%a%s]*) modifier magnitudes` and
/// `(%d+)%% (increased|reduced) effect of (suffix|prefix)es`.
fn percent_pattern(line: &str) -> Option<(f64, String)> {
    let mut rest = line;
    while let Some(percent) = rest.find('%') {
        let digits_start = rest[..percent]
            .rfind(|c: char| !c.is_ascii_digit())
            .map_or(0, |i| i + 1);
        let amount = rest[digits_start..percent].parse::<f64>().ok();
        let after = &rest[percent + 1..];
        rest = after;
        let Some(amount) = amount else {
            continue;
        };
        let Some((sign, tail)) =
            [("increased", 1.0), ("reduced", -1.0)]
                .iter()
                .find_map(|(word, sign)| {
                    after
                        .strip_prefix(' ')
                        .and_then(|t| t.strip_prefix(word))
                        .map(|t| (*sign, t))
                })
        else {
            continue;
        };
        if let Some(tags) = tail.trim_start().strip_prefix("effect of ") {
            if let Some(kind) = ["suffix", "prefix"]
                .into_iter()
                .find(|kind| tags.starts_with(&format!("{kind}es")))
            {
                return Some((sign * amount, kind.to_owned()));
            }
        } else if let Some(end) = tail.find(MAGNITUDES) {
            let tags = tail[..end].trim_start();
            if tags.chars().all(|c| c.is_ascii_alphabetic() || c == ' ') {
                return Some((sign * amount, tags.to_owned()));
            }
        }
    }
    None
}

/// `([%a%s]*) modifier magnitudes are doubled`: the tag words before the phrase.
fn doubled_pattern(line: &str) -> Option<String> {
    let end = line.find(&format!("{MAGNITUDES} are doubled"))?;
    let before = &line[..end];
    let start = before
        .rfind(|c: char| !(c.is_ascii_alphabetic() || c.is_ascii_whitespace()))
        .map_or(0, |i| i + 1);
    Some(before[start..].to_owned())
}

fn parse_line(text: &str) -> Option<Magnitude> {
    let lower = text.to_lowercase();
    let (quality, tags, multiplier) = if let Some((quality, tags)) = percent_pattern(&lower) {
        (quality, tags, None)
    } else {
        (100.0, doubled_pattern(&lower)?, Some(2.0))
    };
    if tags.trim() == "explicit physical and chaos damage" {
        return Some(Magnitude {
            tags: vec!["damage".to_owned()],
            any_tags: vec!["physical", "chaos"],
            quality,
            multiplier: None,
            mod_type: Some("explicit".to_owned()),
        });
    }
    let mut magnitude = Magnitude {
        tags: Vec::new(),
        any_tags: Vec::new(),
        quality,
        multiplier,
        mod_type: None,
    };
    for word in tags.split_whitespace().map(tag_word) {
        if matches!(word, "implicit" | "explicit" | "enchant") {
            magnitude.mod_type = Some(word.to_owned());
        } else {
            magnitude.tags.push(word.to_owned());
        }
    }
    Some(magnitude)
}

/// True for lines of skills that an item grants. Their values are levels, not magnitudes.
fn grants_skill(line: &ItemModLine) -> bool {
    let text = line.text.to_lowercase();
    text.starts_with("grants level ") || text.starts_with("trigger level ")
}

fn matches_line(magnitude: &Magnitude, line: &ItemModLine) -> bool {
    let tags = &line.tags;
    let has = |name: &str| {
        tags.tags.iter().any(|t| t == name)
            || match name {
                "unveiled" => tags.unveiled,
                "prefix" => tags.prefix,
                "suffix" => tags.suffix,
                _ => false,
            }
    };
    magnitude.tags.iter().all(|tag| has(tag))
        && (magnitude.any_tags.is_empty() || magnitude.any_tags.iter().any(|tag| has(tag)))
}

impl Parser<'_> {
    /// Applies the magnitude lines of an item to its implicit, explicit, and enchant lines.
    pub(super) fn apply_magnitudes(&mut self) {
        if !(self.item.advanced_copy || self.item.crafted) {
            return;
        }
        let item = &self.item;
        let magnitudes: Vec<Magnitude> = [&item.implicit_mods, &item.explicit_mods, &item.enchants]
            .into_iter()
            .flatten()
            .filter(|line| !line.tags.disabled)
            .filter_map(|line| {
                let range = line.tags.range.unwrap_or(DEFAULT_ITEM_AFFIX_QUALITY);
                let text = apply_range(
                    &line.text,
                    RangeInput::One(range),
                    line.tags.value_scalar.unwrap_or(1.0),
                    line.tags.corrupted_range,
                );
                parse_line(&text)
            })
            .collect();
        for magnitude in &magnitudes {
            scale_lines(&mut self.item, magnitude);
        }
    }
}

fn scale_lines(item: &mut ParsedItem, magnitude: &Magnitude) {
    let active: Vec<(bool, bool)> = [&item.implicit_mods, &item.explicit_mods, &item.enchants]
        .into_iter()
        .flatten()
        .map(|line| {
            (
                item.mod_line_variant_count(&line.tags) > 0,
                grants_skill(line),
            )
        })
        .collect();
    let mut index = 0;
    let kinds = [
        ("implicit", &mut item.implicit_mods),
        ("explicit", &mut item.explicit_mods),
        ("enchant", &mut item.enchants),
    ];
    for (kind, lines) in kinds {
        for line in lines.iter_mut() {
            let (variant_active, grants) = active[index];
            index += 1;
            if magnitude.mod_type.as_deref().is_some_and(|t| t != kind)
                || !variant_active
                || line.tags.unscalable
                || grants
                || !matches_line(magnitude, line)
            {
                continue;
            }
            let scalar = line.tags.value_scalar.unwrap_or(1.0);
            line.tags.value_scalar = Some(match magnitude.multiplier {
                Some(multiplier) => scalar * multiplier,
                None => scalar + magnitude.quality / 100.0,
            });
        }
    }
}
