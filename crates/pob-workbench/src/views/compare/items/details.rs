//! The lines that the expanded mode of the Items view shows for an item (`DrawItemExpanded`), and
//! the marks of its modifier lines against the other item.

use std::collections::BTreeMap;

use pob_core::item::card::CardSection;

use super::ItemSide;
use crate::BuildView;

/// The base values and the modifier lines of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemDetails {
    /// Weapon, armour, or flask values, for example `Armour: 120`.
    pub properties: Vec<String>,
    /// The modifier lines of each section with lines: enchants, implicits, then explicits.
    pub mod_sections: Vec<Vec<String>>,
    /// `Corrupted`, `Split`, and `Mirrored`.
    pub flags: Vec<String>,
}

const FLAGS: [&str; 3] = ["Corrupted", "Mirrored", "Split"];
const SEPARATOR: &str = "--------";

/// Rarities whose item text has a name line and a base line.
const NAMED: [&str; 3] = ["rare", "unique", "relic"];

/// The modifier sections of upstream `DrawItemExpanded`, in order.
const MOD_SECTIONS: [CardSection; 3] = [
    CardSection::Enchant,
    CardSection::Implicit,
    CardSection::Explicit,
];

/// Whether a line is item metadata such as `Item Level: 84`: a capital, then letters and spaces,
/// then a colon.
fn is_metadata(line: &str) -> bool {
    let Some((head, _)) = line.split_once(':') else {
        return false;
    };
    head.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && head.chars().all(|c| c.is_ascii_alphabetic() || c == ' ')
}

fn trimmed_lines(raw: &str) -> impl Iterator<Item = &str> {
    raw.lines().map(str::trim)
}

/// The modifier lines of item text without a computed card: the lines after the header.
fn raw_mods(side: &ItemSide) -> Vec<String> {
    let header = if NAMED.contains(&side.rarity.as_str()) {
        3
    } else {
        2
    };
    trimmed_lines(&side.raw)
        .skip(header)
        .filter(|line| !line.is_empty() && *line != SEPARATOR && !is_metadata(line))
        .filter(|line| !FLAGS.contains(line))
        .map(str::to_owned)
        .collect()
}

fn with_lines(sections: Vec<Vec<String>>) -> Vec<Vec<String>> {
    sections
        .into_iter()
        .filter(|lines| !lines.is_empty())
        .collect()
}

/// The lines of `side`, an item of `build`. The computed card of the item gives its values and
/// its lines in sections; without one, the item text gives its modifier lines.
#[must_use]
pub fn item_details(build: &BuildView, side: &ItemSide) -> ItemDetails {
    let flags = trimmed_lines(&side.raw)
        .filter(|line| FLAGS.contains(line))
        .map(str::to_owned)
        .collect();
    let Some(card) = build.item_cards.get(&side.id) else {
        return ItemDetails {
            properties: Vec::new(),
            mod_sections: with_lines(vec![raw_mods(side)]),
            flags,
        };
    };
    let lines: Vec<_> = card.lines.iter().filter(|line| !line.disabled).collect();
    let mod_sections = MOD_SECTIONS
        .iter()
        .map(|section| {
            lines
                .iter()
                .filter(|line| line.section == *section)
                .map(|line| line.text.clone())
                .collect()
        })
        .collect();
    ItemDetails {
        properties: card
            .properties
            .iter()
            .map(|property| format!("{}: {}", property.label, property.value))
            .collect(),
        mod_sections: with_lines(mod_sections),
        flags,
    }
}

/// The mark of a modifier line against the lines of the other item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModMark {
    /// The other item has the same line.
    None,
    /// Only this item has the modifier (`+ `).
    Added,
    /// This item has a higher value of the modifier (`> `).
    Higher,
    /// This item has a lower value of the modifier (`< `).
    Lower,
}

impl ModMark {
    /// The text before the line.
    #[must_use]
    pub const fn prefix(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Added => "+ ",
            Self::Higher => "> ",
            Self::Lower => "< ",
        }
    }
}

/// The length of the number at the start of `text`, as `-?\d+\.?\d*` matches it.
fn number_len(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut at = usize::from(bytes.first() == Some(&b'-'));
    let digits = |from: usize| {
        bytes[from..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let whole = digits(at);
    if whole == 0 {
        return None;
    }
    at += whole;
    if bytes.get(at) == Some(&b'.') {
        at += 1 + digits(at + 1);
    }
    Some(at)
}

/// The numbers of `line` and the line with each number replaced by `#` (`modLineTemplate`).
fn split_numbers(line: &str) -> (String, Vec<f64>) {
    let mut template = String::with_capacity(line.len());
    let mut numbers = Vec::new();
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        if let Some(len) = number_len(rest) {
            numbers.push(rest[..len].parse().unwrap_or(f64::NAN));
            template.push('#');
            rest = &rest[len..];
        } else {
            template.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    (template, numbers)
}

/// The middle of a `# to #` range, else the first number (`modLineValue`).
fn mod_value(line: &str) -> f64 {
    let (template, numbers) = split_numbers(line);
    if let Some(at) = template.find("# to #") {
        let index = template[..at].matches('#').count();
        if let (Some(low), Some(high)) = (numbers.get(index), numbers.get(index + 1)) {
            return (low + high) / 2.0;
        }
    }
    numbers.first().copied().unwrap_or(f64::NAN)
}

/// The lines of an item by template (`buildModMap`). A later line of a template replaces an
/// earlier one.
#[must_use]
pub fn mod_marks(lines: &[String]) -> BTreeMap<String, String> {
    lines
        .iter()
        .map(|line| (split_numbers(line).0, line.clone()))
        .collect()
}

/// `Added` for a line that only this item has, `Higher` or `Lower` for a higher or lower value
/// of the same modifier. `other` is [`mod_marks`] of the other item.
#[must_use]
pub fn mod_mark(line: &str, other: &BTreeMap<String, String>) -> ModMark {
    let Some(other_line) = other.get(&split_numbers(line).0) else {
        return ModMark::Added;
    };
    if other_line == line {
        return ModMark::None;
    }
    let (mine, theirs) = (mod_value(line), mod_value(other_line));
    if mine > theirs {
        ModMark::Higher
    } else if mine < theirs {
        ModMark::Lower
    } else {
        ModMark::None
    }
}
