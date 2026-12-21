//! Roll and magnitude rules of the values in a modifier line (`data.modScalability`, and the
//! table path of `itemLib.applyRange`).
//!
//! The table tells for each value of a line if modifier magnitudes scale it, and with which
//! precision the game stores and shows it.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

mod lookup;

pub use self::lookup::{LookupOption, StatLookups};

/// The rules of the values of each line. A line has `#` in place of its values.
type LineRules = HashMap<String, Vec<ValueRule>>;

/// The value rules of every modifier line. A clone shares the table.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "LineRules", into = "LineRules")]
pub struct ModScalability {
    lines: Arc<LineRules>,
}

impl From<LineRules> for ModScalability {
    fn from(lines: LineRules) -> Self {
        Self {
            lines: Arc::new(lines),
        }
    }
}

impl From<ModScalability> for LineRules {
    fn from(table: ModScalability) -> Self {
        Arc::unwrap_or_clone(table.lines)
    }
}

/// The rule of one value of a line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValueRule {
    /// Modifier magnitudes scale the value.
    scalable: bool,
    /// Names of the number formats of the game, applied in order.
    formats: Vec<String>,
}

/// Roll positions of the ranges of a line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Roll<'a> {
    /// One position for every range.
    One(f64),
    /// One position for each range. A range without a position uses 0.5.
    Each(&'a [f64]),
}

impl Roll<'_> {
    /// The position of the range at `index`.
    #[must_use]
    pub fn at(self, index: usize) -> f64 {
        match self {
            Self::One(value) => value,
            Self::Each(values) => values.get(index).copied().unwrap_or(0.5),
        }
    }
}

/// How the game stores and shows a value.
#[derive(Default)]
struct Precision {
    /// Stored units per shown unit.
    units: Option<f64>,
    /// Shown decimals.
    decimals: Option<i32>,
    /// Trailing zeros are not shown.
    if_required: bool,
}

impl Precision {
    fn of(formats: &[String]) -> Self {
        let mut precision = Self::default();
        for format in formats {
            let (units, decimals, if_required) = match format.as_str() {
                "divide_by_two_0dp" => (2.0, Some(0), true),
                "divide_by_three" => (3.0, None, false),
                "divide_by_four" => (4.0, None, false),
                "divide_by_five" => (5.0, None, false),
                "divide_by_six" => (6.0, None, false),
                "divide_by_ten_0dp" | "divide_by_twenty_then_double_0dp" => (10.0, Some(0), false),
                "divide_by_ten_1dp" | "locations_to_metres" => (10.0, Some(1), false),
                "divide_by_ten_1dp_if_required" => (10.0, Some(1), true),
                "divide_by_twelve" => (12.0, None, false),
                "divide_by_fifteen_0dp" => (15.0, Some(0), false),
                "divide_by_twenty" => (20.0, None, false),
                "divide_by_one_hundred" | "divide_by_one_hundred_and_negate" => {
                    (100.0, None, false)
                }
                "divide_by_one_hundred_0dp" => (100.0, Some(0), false),
                "divide_by_one_hundred_1dp" => (100.0, Some(1), false),
                "divide_by_one_hundred_2dp" => (100.0, Some(2), false),
                "divide_by_one_hundred_2dp_if_required" => (100.0, Some(2), true),
                "divide_by_one_thousand"
                | "milliseconds_to_seconds"
                | "milliseconds_to_seconds_halved" => (1000.0, None, false),
                "divide_by_ten_thousand_1dp" => (10_000.0, Some(1), false),
                "per_minute_to_per_second" => (60.0, None, false),
                "per_minute_to_per_second_0dp" => (60.0, Some(0), false),
                "per_minute_to_per_second_1dp" => (60.0, Some(1), false),
                "per_minute_to_per_second_2dp" => (60.0, Some(2), false),
                "per_minute_to_per_second_2dp_if_required" => (60.0, Some(2), true),
                "milliseconds_to_seconds_0dp" => (1000.0, Some(0), false),
                "milliseconds_to_seconds_1dp" => (1000.0, Some(1), false),
                "milliseconds_to_seconds_2dp" => (1000.0, Some(2), false),
                "milliseconds_to_seconds_2dp_if_required" => (1000.0, Some(2), true),
                "deciseconds_to_seconds" => (10.0, None, false),
                _ => continue,
            };
            precision.units = Some(units);
            precision.decimals = decimals.or(precision.decimals);
            precision.if_required |= if_required;
        }
        precision
    }
}

fn is_one(value: f64) -> bool {
    (value - 1.0).abs() < f64::EPSILON
}

/// `roundSymmetric`
fn round_symmetric(value: f64, decimals: i32) -> f64 {
    let factor = 10_f64.powi(decimals);
    (value.abs().mul_add(factor, 0.5)).floor() / factor * value.signum()
}

impl ValueRule {
    /// `itemLib.formatValue`
    fn format(&self, text: &str, value_scalar: f64, base_scalar: f64) -> String {
        let Ok(value) = text.parse::<f64>() else {
            return text.to_owned();
        };
        let precision = Precision::of(&self.formats);
        let units = precision.units.unwrap_or(1.0);
        let mut value = round_symmetric(value * units, 0);
        if self.scalable && !is_one(base_scalar) {
            value = value.mul_add(base_scalar, 0.5).trunc();
        }
        if self.scalable && !is_one(value_scalar) {
            value = (value * value_scalar).trunc();
        }
        value /= units;
        match precision.decimals {
            Some(decimals) => {
                let value = round_symmetric(value, decimals);
                if precision.if_required {
                    number_text(value)
                } else {
                    format!("{value:.*}", usize::try_from(decimals).unwrap_or(0))
                }
            }
            None if units >= 100.0 => number_text(round_symmetric(value, 2)),
            None if units >= 10.0 => number_text(round_symmetric(value, 1)),
            None => number_text(round_symmetric(value, 0)),
        }
    }
}

/// Formats a number like Lua `tostring` (`%.14g`), for values of ordinary magnitude.
fn number_text(value: f64) -> String {
    let text = format!("{value:.12}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.to_owned()
}

/// Length of `%d+%.?%d*` at the start of `text`.
fn digits_len(text: &[u8]) -> Option<usize> {
    let run = |from: usize| {
        text[from..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let whole = run(0);
    if whole == 0 {
        return None;
    }
    let dot = usize::from(text.get(whole) == Some(&b'.'));
    Some(whole + dot + if dot == 1 { run(whole + 1) } else { 0 })
}

/// Length of `%-?%d+%.?%d*` at the start of `text`.
fn number_len(text: &[u8]) -> Option<usize> {
    let sign = usize::from(text.first() == Some(&b'-'));
    Some(sign + digits_len(&text[sign..])?)
}

/// `[+-]?(min-max)` at the start of `text`: the sign, the bounds, and the length.
fn range_at(text: &str) -> Option<(Option<char>, f64, f64, usize)> {
    let sign = text.chars().next().filter(|c| matches!(c, '+' | '-'));
    let open = usize::from(sign.is_some());
    let body = text.get(open..)?.strip_prefix('(')?;
    let min = number_len(body.as_bytes())?;
    let rest = body.get(min..)?.strip_prefix('-')?;
    let max = number_len(rest.as_bytes())?;
    rest.get(max..)?.strip_prefix(')')?;
    Some((
        sign,
        body[..min].parse().ok()?,
        rest[..max].parse().ok()?,
        open + min + max + 3,
    ))
}

/// Copies `text` and replaces each place where `replace` matches. `replace` returns the length of
/// the match and the new text.
fn rewrite(text: &str, mut replace: impl FnMut(&str) -> Option<(usize, String)>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let length = if let Some((length, new)) = replace(rest) {
            out.push_str(&new);
            length
        } else {
            out.push(first);
            first.len_utf8()
        };
        rest = &rest[length..];
    }
    out
}

/// Returns the antonym of an increase or decrease word.
#[must_use]
pub fn antonym(word: &str) -> Option<&'static str> {
    match word {
        "increased" => Some("reduced"),
        "reduced" => Some("increased"),
        "more" => Some("less"),
        "less" => Some("more"),
        _ => None,
    }
}

/// `%-(%d+%.?%d*%%) (%a+)` at the start of `text`, when the word has an antonym.
fn negative_percent_at(text: &str) -> Option<(usize, String)> {
    let body = text.strip_prefix('-')?;
    let number = digits_len(body.as_bytes())?;
    let rest = body.get(number..)?.strip_prefix("% ")?;
    let word = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
    let opposite = antonym(&rest[..word])?;
    Some((
        number + word + 3,
        format!("{}% {opposite}", &body[..number]),
    ))
}

/// Replaces the values of `line` with `#`. Returns the new line and the values.
fn strip_values(line: &str, roll: Roll<'_>) -> (String, Vec<String>) {
    let mut index = 0;
    let rolled = rewrite(line, |rest| {
        let (sign, min, max, length) = range_at(rest)?;
        let mut value = roll.at(index).mul_add(max - min, min);
        index += 1;
        if sign == Some('-') {
            value = -value;
        }
        let plus = if sign == Some('+') && value > 0.0 {
            "+"
        } else {
            ""
        };
        Some((length, format!("{plus}{}", number_text(value))))
    });
    let mut values = Vec::new();
    let stripped = rewrite(&rewrite(&rolled, negative_percent_at), |rest| {
        let length = number_len(rest.as_bytes())?;
        values.push(rest[..length].to_owned());
        Some((length, "#".to_owned()))
    });
    (stripped, values)
}

/// Puts the values at `indices` back into a stripped line.
fn substitute(line: &str, values: &[String], indices: &[usize]) -> String {
    let mut out = String::with_capacity(line.len());
    for (index, part) in line.split('#').enumerate() {
        if let Some(previous) = index.checked_sub(1) {
            if indices.contains(&previous) {
                out.push_str(&values[previous]);
            } else {
                out.push('#');
            }
        }
        out.push_str(part);
    }
    out
}

/// Calls `found` with each sorted combination of `size` indices below `count`, in order.
fn combinations<T>(
    count: usize,
    size: usize,
    indices: &mut Vec<usize>,
    found: &mut impl FnMut(&[usize]) -> Option<T>,
) -> Option<T> {
    if indices.len() == size {
        return found(indices);
    }
    for index in indices.last().map_or(0, |last| last + 1)..count {
        indices.push(index);
        let result = combinations(count, size, indices, found);
        if result.is_some() {
            return result;
        }
        indices.pop();
    }
    None
}

/// Lines with more values than this have no rule in the table.
const MAX_VALUES: usize = 8;

impl ModScalability {
    /// The rules of a line, with the line that has `#` only for the values with a rule. A line
    /// with more literal values wins, because a narrow line can have other rules than a general
    /// line.
    fn find(
        &self,
        stripped: &str,
        values: &[String],
    ) -> Option<(String, Vec<usize>, &[ValueRule])> {
        (0..=values.len()).rev().find_map(|size| {
            combinations(values.len(), size, &mut Vec::new(), &mut |indices| {
                let line = substitute(stripped, values, indices);
                let rules = self.lines.get(&line.replace("+#", "#"))?;
                let open = (0..values.len()).filter(|i| !indices.contains(i)).collect();
                Some((line, open, rules.as_slice()))
            })
        })
    }

    /// Resolves the ranges of a line and scales its values. Returns `None` when the table does not
    /// have the line.
    ///
    /// `value_scalar` is the factor of catalysts and modifier magnitudes. `base_scalar` is the
    /// factor of a corrupted value.
    #[must_use]
    pub fn apply_range(
        &self,
        line: &str,
        roll: Roll<'_>,
        value_scalar: f64,
        base_scalar: f64,
    ) -> Option<String> {
        if self.lines.is_empty() {
            return None;
        }
        let (stripped, values) = strip_values(line, roll);
        if values.len() > MAX_VALUES {
            return None;
        }
        let (template, open, rules) = self.find(&stripped, &values)?;
        let mut next = open.iter().enumerate();
        let mut out = String::with_capacity(line.len());
        for (index, part) in template.split('#').enumerate() {
            if index > 0
                && let Some((at, &value)) = next.next()
            {
                let text = &values[value];
                match rules.get(at) {
                    Some(rule) => out.push_str(&rule.format(text, value_scalar, base_scalar)),
                    None => out.push_str(text),
                }
            }
            out.push_str(part);
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::{ModScalability, Roll};

    fn table() -> Result<ModScalability, serde_json::Error> {
        serde_json::from_value(serde_json::json!({
            "Regenerate # Life per second":
                [{"scalable": true, "formats": ["per_minute_to_per_second"]}],
            "# to maximum Life": [{"scalable": true, "formats": []}],
            "Adds # to # Fire Damage": [
                {"scalable": true, "formats": []}, {"scalable": true, "formats": []},
            ],
            "#% increased Damage per # Strength": [
                {"scalable": true, "formats": []}, {"scalable": false, "formats": []},
            ],
            "#% increased Area": [{"scalable": true, "formats": []}],
            "#% reduced Area": [{"scalable": true, "formats": ["negate"]}],
            "10% increased Area": [{"scalable": false, "formats": []}],
        }))
    }

    fn resolve(line: &str, roll: f64, scalar: f64) -> Option<String> {
        table()
            .ok()?
            .apply_range(line, Roll::One(roll), scalar, 1.0)
    }

    #[test]
    fn a_rolled_value_keeps_the_precision_of_the_game() {
        assert_eq!(
            resolve("Regenerate (10-15) Life per second", 0.5, 1.0).as_deref(),
            Some("Regenerate 12.5 Life per second")
        );
        assert_eq!(
            resolve("+(10-15) to maximum Life", 0.5, 1.0).as_deref(),
            Some("+13 to maximum Life")
        );
    }

    #[test]
    fn a_magnitude_scales_only_the_scalable_values() {
        assert_eq!(
            resolve("5% increased Damage per 10 Strength", 0.0, 1.2).as_deref(),
            Some("6% increased Damage per 10 Strength")
        );
        assert_eq!(
            resolve("Adds (3-5) to 9 Fire Damage", 1.0, 1.5).as_deref(),
            Some("Adds 7 to 13 Fire Damage")
        );
    }

    #[test]
    fn a_line_with_more_literal_values_wins() {
        assert_eq!(
            resolve("10% increased Area", 0.0, 2.0).as_deref(),
            Some("10% increased Area")
        );
        assert_eq!(
            resolve("11% increased Area", 0.0, 2.0).as_deref(),
            Some("22% increased Area")
        );
    }

    #[test]
    fn a_negative_roll_takes_the_antonym() {
        assert_eq!(
            resolve("(-20-10)% increased Area", 0.0, 1.0).as_deref(),
            Some("20% reduced Area")
        );
    }

    #[test]
    fn an_unknown_line_has_no_result() {
        assert_eq!(resolve("(1-2) unknown", 0.5, 1.0), None);
    }
}
