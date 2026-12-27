//! The trade stat of a mod line: the line matches the text of a trade stat of the trade data,
//! with `#` for each value (`TradeHelpers.findTradeHash` and `findTradeIdOption`).

use std::collections::{BTreeMap, HashMap, HashSet};

use pob_build::trade::TradeData;
use pob_core::Game;
use pob_core::item::timeless_seed;
use serde_json::{Value, json};

/// The trade stats of a mod line.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct StatMatch {
    /// IDs of the trade stats. More than one when the text of the line is ambiguous.
    pub(super) ids: Vec<String>,
    /// The text of the trade stats in lower case, with `#` for each number.
    pub(super) pattern: String,
    /// The value of the line, or the middle of a `# to #` range. `None` when the trade stat has
    /// no value.
    pub(super) value: Option<f64>,
    /// The line has the opposite word of the trade stat, such as `reduced` for `increased`.
    pub(super) invert: bool,
    /// The exact value of a trade stat with options, such as the notable of an anoint.
    pub(super) option: Option<Value>,
}

/// The trade stats of the trade data by the text of each stat.
#[derive(Debug, Default)]
pub(super) struct StatIndex {
    /// The stat parts (`stat_123`) of the trade stats with each text pattern, with the fixed
    /// numbers of each stat.
    by_pattern: HashMap<String, BTreeMap<String, Vec<Number>>>,
    /// The stats with options: the ID and the option of each exact text.
    options: HashMap<String, (String, Value)>,
    /// Every trade stat ID that the data has.
    known: HashSet<String>,
}

/// A number of a text, or `None` for the `#` of a trade stat.
type Number = Option<f64>;

/// `text` in lower case with `#` for each number: the sign of a number goes, and the numbers.
pub(super) fn pattern(text: &str) -> (String, Vec<Number>) {
    let text = text.to_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut values = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() {
            values.push(Some(read_number(&mut chars)));
            out.push('#');
            continue;
        }
        chars.next();
        match (c, chars.peek()) {
            ('+' | '-', Some('#')) => {}
            ('+' | '-', Some(next)) if next.is_ascii_digit() => {
                let number = read_number(&mut chars);
                values.push(Some(if c == '-' { -number } else { number }));
                out.push('#');
            }
            ('#', _) => {
                values.push(None);
                out.push('#');
            }
            _ => out.push(c),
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

/// The value of a line with the numbers `values`: the middle of a `# to #` range, else the first
/// number that `stat`, the numbers of the trade stat, does not fix.
fn line_value(pattern: &str, stat: &[Number], values: &[Number]) -> Option<f64> {
    let open = |index: usize| {
        let fixed = stat.get(index).copied().flatten();
        values
            .get(index)
            .copied()
            .flatten()
            .filter(|_| fixed.is_none())
    };
    if let Some(at) = pattern.find("# to #") {
        let index = pattern[..at].matches('#').count();
        if let (Some(low), Some(high)) = (open(index), open(index + 1)) {
            return Some(f64::midpoint(low, high));
        }
    }
    (0..values.len()).find_map(open)
}

/// Whether the numbers `values` of a line have each fixed number of the trade stat `stat`, such
/// as the 10 of `#% increased Damage per 10 Strength`.
fn has_fixed_numbers(stat: &[Number], values: &[Number]) -> bool {
    stat.iter()
        .zip(values)
        .all(|(fixed, value)| match (fixed, value) {
            (Some(fixed), Some(value)) => fixed.total_cmp(value).is_eq(),
            _ => true,
        })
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
    }
    .to_owned();
    Some(StatMatch {
        ids: vec![format!("explicit.pseudo_timeless_jewel_{conqueror}")],
        pattern: line,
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
            let (key, numbers) = pattern(&query_mod.text);
            index
                .by_pattern
                .entry(key)
                .or_default()
                .insert(stat.to_owned(), numbers);
        }
        index
    }

    /// The trade stats of `kind` (`explicit`, `implicit`, or `enchant`) that the pattern of
    /// `line` has. `invert` tells that the caller swapped the word of the direction.
    fn stats_of(&self, kind: &str, line: &str, invert: bool) -> Option<StatMatch> {
        let (key, values) = pattern(line);
        let (ids, numbers): (Vec<String>, Vec<&Vec<Number>>) = self
            .by_pattern
            .get(&key)?
            .iter()
            .filter(|(_, numbers)| has_fixed_numbers(numbers, &values))
            .map(|(stat, numbers)| (format!("{kind}.{stat}"), numbers))
            .filter(|(id, _)| self.known.contains(id))
            .unzip();
        Some(StatMatch {
            value: line_value(&key, numbers.first()?, &values),
            ids,
            pattern: key,
            invert,
            option: None,
        })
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
                pattern: exact.trim().to_owned(),
                value: None,
                invert: false,
                option: Some(json!({ "option": option })),
            });
        }
        self.stats_of(kind, line, false)
            .or_else(|| self.stats_of(kind, &swapped(line)?, true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_drop_signs_and_keep_values() {
        assert_eq!(
            pattern("+93 to maximum Life"),
            ("# to maximum life".to_owned(), vec![Some(93.0)])
        );
        assert_eq!(
            pattern("Adds 5 to 10.5 Physical Damage (Local)"),
            (
                "adds # to # physical damage".to_owned(),
                vec![Some(5.0), Some(10.5)]
            )
        );
        assert_eq!(
            pattern("+#% to Fire Resistance"),
            ("#% to fire resistance".to_owned(), vec![None])
        );
        assert_eq!(pattern("-5% to Cold Resistance").1, vec![Some(-5.0)]);
    }

    #[test]
    fn a_line_has_the_value_and_the_fixed_numbers_of_its_stat() -> Result<(), serde_json::Error> {
        let stat = |id: &str, text: &str| json!({ "trade_id": id, "text": text, "ranges": {} });
        let trade = serde_json::from_value(json!({
            "game": "poe1",
            "upstream_commit": "test",
            "query_mods": { "Explicit": {
                "1": stat("explicit.stat_1", "Adds # to # Fire Damage"),
                "2": stat("explicit.stat_2", "#% increased Damage per 15 Strength"),
                "3": stat("explicit.stat_3", "#% increased Damage per 100 Strength"),
                "4": stat("explicit.stat_4", "1% less Damage taken per # Strength"),
                "5": stat("explicit.stat_5", "You gain its Modifiers for 60 seconds"),
            } },
            "pseudo_stats": [],
            "stats": [],
            "wordings": [],
            "currency_names": {},
        }))?;
        let index = StatIndex::new(&trade);
        for (line, id, value) in [
            ("Adds 5 to 10 Fire Damage", "explicit.stat_1", Some(7.5)),
            (
                "3% increased Damage per 15 Strength",
                "explicit.stat_2",
                Some(3.0),
            ),
            (
                "4% increased Damage per 100 Strength",
                "explicit.stat_3",
                Some(4.0),
            ),
            (
                "1% less Damage taken per 200 Strength",
                "explicit.stat_4",
                Some(200.0),
            ),
            (
                "You gain its Modifiers for 60 seconds",
                "explicit.stat_5",
                None,
            ),
        ] {
            let found = index
                .find("explicit", line)
                .map(|found| (found.ids, found.value));
            assert_eq!(found, Some((vec![id.to_owned()], value)), "{line}");
        }
        assert_eq!(
            index.find("explicit", "3% increased Damage per 20 Strength"),
            None
        );
        Ok(())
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
