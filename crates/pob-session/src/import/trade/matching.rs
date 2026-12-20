//! The trade stat of a mod line: the line matches the text of a trade stat of the trade data,
//! with `#` for each value (`TradeHelpers.findTradeHash` and `findTradeIdOption`).

use std::collections::{BTreeSet, HashMap, HashSet};

use pob_build::trade::TradeData;
use pob_core::Game;
use pob_core::item::timeless_seed;
use serde_json::{Value, json};

/// The trade stats of a mod line.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct StatMatch {
    /// IDs of the trade stats. More than one when the text of the line is ambiguous.
    pub(super) ids: Vec<String>,
    /// The value of the line, or the middle of a `# to #` range.
    pub(super) value: Option<f64>,
    /// The line has the opposite word of the trade stat, such as `reduced` for `increased`.
    pub(super) invert: bool,
    /// The exact value of a trade stat with options, such as the notable of an anoint.
    pub(super) option: Option<Value>,
}

/// The trade stats of the trade data by the text of each stat.
#[derive(Debug, Default)]
pub(super) struct StatIndex {
    /// The stat parts (`stat_123`) of the trade stats with each text pattern.
    by_pattern: HashMap<String, BTreeSet<String>>,
    /// The stats with options: the ID and the option of each exact text.
    options: HashMap<String, (String, Value)>,
    /// Every trade stat ID that the data has.
    known: HashSet<String>,
}

/// `text` in lower case with `#` for each number: the sign of a number goes, and the values.
fn pattern(text: &str) -> (String, Vec<f64>) {
    let text = text.to_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut values = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let signed = matches!(c, '+' | '-')
            && chars
                .peek()
                .is_some_and(|next| next.is_ascii_digit() || *next == '#');
        if signed {
            let negative = c == '-';
            if chars.peek() == Some(&'#') {
                continue;
            }
            let number = read_number(&mut chars);
            values.push(if negative { -number } else { number });
            out.push('#');
        } else if c.is_ascii_digit() {
            let mut number = String::from(c);
            number.push_str(&read_digits(&mut chars));
            values.push(number.parse().unwrap_or_default());
            out.push('#');
        } else {
            out.push(c);
        }
    }
    (out.replace(" (local)", "").trim().to_owned(), values)
}

fn read_digits(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> String {
    let mut digits = String::new();
    while let Some(&c) = chars.peek() {
        let decimal = c == '.' && !digits.contains('.');
        if c.is_ascii_digit() || decimal {
            digits.push(c);
            chars.next();
        } else {
            break;
        }
    }
    digits.trim_end_matches('.').to_owned()
}

fn read_number(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> f64 {
    read_digits(chars).parse().unwrap_or_default()
}

/// The value of a line: the middle of a `# to #` range, else the first number.
fn line_value(pattern: &str, values: &[f64]) -> Option<f64> {
    match (pattern.find("# to #"), values) {
        (Some(at), _) => {
            let index = pattern[..at].matches('#').count();
            Some(f64::midpoint(*values.get(index)?, *values.get(index + 1)?))
        }
        (None, [first, ..]) => Some(*first),
        (None, []) => None,
    }
}

/// `line` with its word of a direction swapped (`swapInverse`).
fn swapped(line: &str) -> Option<String> {
    [
        ("increased", "reduced"),
        ("reduced", "increased"),
        ("more", "less"),
        ("less", "more"),
    ]
    .into_iter()
    .find(|(word, _)| line.contains(&format!(" {word} ")))
    .map(|(word, opposite)| line.replacen(&format!(" {word} "), &format!(" {opposite} "), 1))
}

/// The trade stat of a `PoE` 1 timeless jewel line: the seed of the conqueror.
fn timeless(line: &str) -> Option<StatMatch> {
    let line = line.to_lowercase();
    let (seed, conqueror) = timeless_seed(Game::Poe1, line.trim())?;
    // The conqueror Mazcotl kept the trade stat of Ahuana.
    let conqueror = match conqueror {
        "mazcotl" => "ahuana",
        name => name,
    };
    Some(StatMatch {
        ids: vec![format!("explicit.pseudo_timeless_jewel_{conqueror}")],
        value: Some(f64::from(seed)),
        invert: false,
        option: Some(json!({ "min": seed, "max": seed })),
    })
}

impl StatIndex {
    /// The index of the trade stats of `trade`.
    pub(super) fn new(trade: &TradeData) -> Self {
        let mut index = Self::default();
        let mods = trade.query_mods.values().flat_map(|group| group.values());
        for query_mod in mods {
            let id = query_mod.trade_id.as_str();
            if let Some((stat, option)) = id.split_once('|') {
                let option = option
                    .parse::<i64>()
                    .map_or_else(|_| json!(option), |number| json!(number));
                let text = query_mod.text.to_lowercase();
                index.options.insert(text, (stat.to_owned(), option));
                continue;
            }
            let Some((_, stat)) = id.split_once('.') else {
                continue;
            };
            index.known.insert(id.to_owned());
            let (key, _) = pattern(&query_mod.text);
            index
                .by_pattern
                .entry(key)
                .or_default()
                .insert(stat.to_owned());
        }
        index
    }

    /// The trade stats of `kind` (`explicit`, `implicit`, or `enchant`) that the pattern of
    /// `line` has.
    fn stats_of(&self, kind: &str, line: &str) -> Option<(Vec<String>, Option<f64>)> {
        let (key, values) = pattern(line);
        let ids: Vec<String> = self
            .by_pattern
            .get(&key)?
            .iter()
            .map(|stat| format!("{kind}.{stat}"))
            .filter(|id| self.known.contains(id))
            .collect();
        (!ids.is_empty()).then(|| (ids, line_value(&key, &values)))
    }

    /// The trade stats of the mod line `line` of `kind`, or `None` when the trade data has no
    /// stat for it.
    pub(super) fn find(&self, kind: &str, line: &str) -> Option<StatMatch> {
        if let Some(found) = timeless(line) {
            return Some(found);
        }
        let exact = line.to_lowercase();
        if let Some((id, option)) = self.options.get(exact.trim()) {
            return Some(StatMatch {
                ids: vec![id.clone()],
                value: None,
                invert: false,
                option: Some(json!({ "option": option })),
            });
        }
        if let Some((ids, value)) = self.stats_of(kind, line) {
            return Some(StatMatch {
                ids,
                value,
                invert: false,
                option: None,
            });
        }
        let (ids, value) = self.stats_of(kind, &swapped(line)?)?;
        Some(StatMatch {
            ids,
            value,
            invert: true,
            option: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_drop_signs_and_keep_values() {
        assert_eq!(
            pattern("+93 to maximum Life"),
            ("# to maximum life".to_owned(), vec![93.0])
        );
        assert_eq!(
            pattern("Adds 5 to 10.5 Physical Damage (Local)"),
            ("adds # to # physical damage".to_owned(), vec![5.0, 10.5])
        );
        assert_eq!(pattern("+#% to Fire Resistance").0, "#% to fire resistance");
        assert_eq!(pattern("-5% to Cold Resistance").1, vec![-5.0]);
        assert_eq!(
            line_value("adds # to # physical damage", &[5.0, 10.0]),
            Some(7.5)
        );
    }

    #[test]
    fn timeless_lines_find_the_seed_of_the_conqueror() {
        let found = timeless("Bathed in the blood of 2000 sacrificed in the name of Mazcotl");
        assert_eq!(
            found.map(|found| (found.ids, found.option)),
            Some((
                vec!["explicit.pseudo_timeless_jewel_ahuana".to_owned()],
                Some(json!({ "min": 2000, "max": 2000 }))
            ))
        );
    }
}
