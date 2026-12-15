//! Port of the range and value-scalar helpers in `ItemTools.lua`.
//!
//! The `data.modScalability` table path of `itemLib.applyRange` is in
//! [`pob_core::mod_scalability`].

use pob_core::mod_scalability::Roll;

use super::scan::{lua_tostring, push_next_char, replace_ranges, rewrite_with, scan_number};
use super::types::{ItemModLine, ParsedItem};

/// Default roll position for lines without a stored range (`main.defaultItemAffixQuality`).
pub const DEFAULT_ITEM_AFFIX_QUALITY: f64 = 0.5;

/// Default decimal precision for high-precision lines (`data.defaultHighPrecision`).
const DEFAULT_HIGH_PRECISION: u32 = 1;

/// Returns the opposite wording for `-N% increased` style text (`antonymFunc`).
fn antonym(num: &str, word: &str) -> String {
    let opposite = match word {
        "increased" => "reduced",
        "reduced" => "increased",
        "more" => "less",
        "less" => "more",
        _ => return format!("-{num} {word}"),
    };
    format!("{num} {opposite}")
}

/// Rewrites `-N% word` (integer percent) with [`antonym`]: `%-(%d+%%) (%a+)`.
fn replace_negative_percent(s: &str) -> String {
    rewrite_with(
        s,
        |b| b == b'-',
        |s, i, out| {
            let (end, num, word) = negative_percent_at(s, i)?;
            out.push_str(&antonym(num, word));
            Some(end)
        },
    )
}

fn negative_percent_at(s: &str, i: usize) -> Option<(usize, &str, &str)> {
    let bytes = s.as_bytes();
    let digits_start = i + 1;
    let mut j = digits_start;
    while bytes.get(j).is_some_and(u8::is_ascii_digit) {
        j += 1;
    }
    if j == digits_start || bytes.get(j) != Some(&b'%') || bytes.get(j + 1) != Some(&b' ') {
        return None;
    }
    let word_start = j + 2;
    let mut k = word_start;
    while bytes.get(k).is_some_and(u8::is_ascii_alphabetic) {
        k += 1;
    }
    (k > word_start).then(|| (k, &s[digits_start..=j], &s[word_start..k]))
}

fn parse_num(text: &str) -> f64 {
    text.parse().unwrap_or(0.0)
}

/// Returns true for lines whose value is zero and are hidden in the UI (`isZeroValueLine`).
#[must_use]
pub fn is_zero_value_line(line: &str) -> bool {
    starts_with_zero(line)
        || (contains_zero_token(line) && !has_nonzero_to_range(line))
        || line.contains(" 0-0 ")
        || line.contains(" 0 to 0 ")
}

/// `^%+?0%%? `
fn starts_with_zero(line: &str) -> bool {
    zero_token_len(line.as_bytes()).is_some()
}

/// Length of `%+?0%%? ` at the start of `bytes`.
fn zero_token_len(bytes: &[u8]) -> Option<usize> {
    let mut i = usize::from(bytes.first() == Some(&b'+'));
    if bytes.get(i) != Some(&b'0') {
        return None;
    }
    i += 1;
    if bytes.get(i) == Some(&b'%') {
        i += 1;
    }
    (bytes.get(i) == Some(&b' ')).then_some(i + 1)
}

/// ` %+?0%%? `
fn contains_zero_token(line: &str) -> bool {
    line.char_indices()
        .any(|(i, c)| c == ' ' && zero_token_len(&line.as_bytes()[i + 1..]).is_some())
}

/// `0 to [1-9]` or `0%% to %d+%%`.
fn has_nonzero_to_range(line: &str) -> bool {
    let bytes = line.as_bytes();
    line.match_indices("0 to ").any(|(i, m)| {
        bytes
            .get(i + m.len())
            .is_some_and(|b| (b'1'..=b'9').contains(b))
    }) || line.match_indices("0% to ").any(|(i, m)| {
        let rest = &line[i + m.len()..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        digits > 0 && rest.as_bytes().get(digits) == Some(&b'%')
    })
}

impl ParsedItem {
    /// The text of a modifier line with its ranges resolved and its values scaled.
    #[must_use]
    pub fn mod_line_value(&self, line: &ItemModLine) -> String {
        let roll = line.tags.range.unwrap_or(DEFAULT_ITEM_AFFIX_QUALITY);
        self.mod_line_value_at(line, roll)
    }

    /// The text of a modifier line with its ranges at `roll` (0 to 1) and its values scaled.
    #[must_use]
    pub fn mod_line_value_at(&self, line: &ItemModLine, roll: f64) -> String {
        let scalar = line.tags.value_scalar.unwrap_or(1.0);
        let base_scalar = line.tags.corrupted_range;
        self.mod_scalability
            .apply_range(
                &line.text,
                Roll::One(roll),
                scalar,
                base_scalar.unwrap_or(1.0),
            )
            .unwrap_or_else(|| apply_range(&line.text, Roll::One(roll), scalar, base_scalar))
    }

    /// The text of a modifier line with a specific `corrupted_range` multiplier applied.
    #[must_use]
    pub fn mod_line_value_with_corrupted_range(
        &self,
        line: &ItemModLine,
        corrupted_range: f64,
    ) -> String {
        let roll = line.tags.range.unwrap_or(DEFAULT_ITEM_AFFIX_QUALITY);
        let scalar = line.tags.value_scalar.unwrap_or(1.0);
        self.mod_scalability
            .apply_range(&line.text, Roll::One(roll), scalar, corrupted_range)
            .unwrap_or_else(|| {
                apply_range(&line.text, Roll::One(roll), scalar, Some(corrupted_range))
            })
    }
}

/// Applies a roll position (0 to 1) to ranged text such as `+(10-20) to maximum Life`, for a line
/// that the `modScalability` table does not have.
///
/// `value_scalar` is the item-wide multiplier (catalyst quality). `base_value_scalar` is the
/// corrupted multiplier (`corruptedRange`).
#[must_use]
pub fn apply_range(
    line: &str,
    range: Roll<'_>,
    value_scalar: f64,
    base_value_scalar: Option<f64>,
) -> String {
    let base_is_one = base_value_scalar.is_none_or(|b| (b - 1.0).abs() < f64::EPSILON);
    let value_is_one = (value_scalar - 1.0).abs() < f64::EPSILON;
    let mut precision_same = true;
    let test_line = if line.contains('-') {
        let rounded = replace_ranges(line, |token, index| {
            let min = parse_num(token.min);
            let max_precision = min + range.at(index) * (parse_num(token.max) - min);
            let min_precision = (max_precision + 0.5).floor();
            if (min_precision - max_precision).abs() > f64::EPSILON {
                precision_same = false;
            }
            let plus = if min_precision < 0.0 { "" } else { token.plus };
            format!("{plus}{}", lua_tostring(min_precision))
        });
        replace_negative_percent(&rounded)
    } else {
        line.to_owned()
    };
    if precision_same && value_is_one && base_is_one {
        return test_line;
    }
    let precision = has_decimal_number(line).then_some(DEFAULT_HIGH_PRECISION);
    let (resolved, numbers) = resolve_ranges(line, range, precision);
    let numbers = if numbers == 0 && has_leading_number(&resolved) {
        1
    } else {
        numbers
    };
    apply_value_scalar(
        &resolved,
        value_scalar,
        base_value_scalar,
        numbers,
        precision,
    )
}

/// `(%d+%.%d*)`
fn has_decimal_number(line: &str) -> bool {
    line.char_indices()
        .any(|(i, c)| c == '.' && i > 0 && line.as_bytes()[i - 1].is_ascii_digit())
}

/// `(%d+%.?%d*)%%? ` anywhere in the line.
fn has_leading_number(line: &str) -> bool {
    line.char_indices().any(|(i, c)| {
        c.is_ascii_digit()
            && scan_number(line, i).is_some_and(|end| {
                let bytes = line.as_bytes();
                let end = if bytes.get(end) == Some(&b'%') {
                    end + 1
                } else {
                    end
                };
                bytes.get(end) == Some(&b' ')
            })
    })
}

/// Resolves every range to a rounded value. Returns the new text and the range count.
fn resolve_ranges(line: &str, range: Roll<'_>, precision: Option<u32>) -> (String, usize) {
    let mut count = 0;
    let power = 10_f64.powi(i32::try_from(precision.unwrap_or(0)).unwrap_or(0));
    let replaced = replace_ranges(line, |token, index| {
        count += 1;
        let min = parse_num(token.min);
        let value =
            ((min + range.at(index) * (parse_num(token.max) - min)) * power + 0.5).floor() / power;
        let plus = if value < 0.0 { "" } else { token.plus };
        format!("{plus}{}", lua_tostring(value))
    });
    (replace_negative_percent(&replaced), count)
}

/// Multiplies the first `numbers` numbers in the line (`itemLib.applyValueScalar`).
#[must_use]
pub fn apply_value_scalar(
    line: &str,
    value_scalar: f64,
    base_value_scalar: Option<f64>,
    numbers: usize,
    precision: Option<u32>,
) -> String {
    let base_is_one = base_value_scalar.is_none_or(|b| (b - 1.0).abs() < f64::EPSILON);
    if (value_scalar - 1.0).abs() < f64::EPSILON && base_is_one {
        return line.to_owned();
    }
    let power = 10_f64.powi(i32::try_from(precision.unwrap_or(0)).unwrap_or(0));
    let scale = |num: &str| -> String {
        let mut value = parse_num(num);
        if let Some(base) = base_value_scalar.filter(|b| (b - 1.0).abs() >= f64::EPSILON) {
            value = (value * base * power + 0.5).floor() / power;
        }
        let bias = if precision.is_some() { 0.0 } else { 0.001 };
        lua_tostring((value * value_scalar * power + bias).floor() / power)
    };
    if precision.is_some() {
        scale_with_precision(line, numbers, scale)
    } else {
        scale_integers(line, numbers, scale)
    }
}

/// `gsub("(%d+%.?%d*)", scale, numbers)`
fn scale_with_precision(line: &str, numbers: usize, scale: impl Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(line.len());
    let mut done = 0;
    let mut i = 0;
    while i < line.len() {
        let c = line.as_bytes()[i];
        if done < numbers && c.is_ascii_digit() {
            let end = scan_number(line, i).unwrap_or(i + 1);
            out.push_str(&scale(&line[i..end]));
            done += 1;
            i = end;
        } else {
            push_next_char(line, &mut i, &mut out);
        }
    }
    out
}

/// `gsub("(%d+)([^%.])", ..., numbers)`: a digit run and one following non-dot character.
fn scale_integers(line: &str, numbers: usize, scale: impl Fn(&str) -> String) -> String {
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut done = 0;
    let mut i = 0;
    while i < line.len() {
        if done < numbers && bytes[i].is_ascii_digit() {
            let run_end = i + bytes[i..].iter().take_while(|b| b.is_ascii_digit()).count();
            // Backtrack like the Lua pattern: a digit can be the suffix character.
            let matched = (i + 1..=run_end).rev().find(|&k| {
                line.get(k..)
                    .and_then(|rest| rest.chars().next())
                    .is_some_and(|c| c != '.')
            });
            if let Some(k) = matched {
                let suffix = line[k..].chars().next().unwrap_or(' ');
                out.push_str(&scale(&line[i..k]));
                out.push(suffix);
                done += 1;
                i = k + suffix.len_utf8();
                continue;
            }
        }
        push_next_char(line, &mut i, &mut out);
    }
    out
}

/// Returns true when the line text changes with the corrupted multiplier (`isModLineScalable`).
#[must_use]
pub fn is_mod_line_scalable(line: &str, range: Roll<'_>, value_scalar: f64) -> bool {
    apply_range(line, range, value_scalar, Some(1.0))
        != apply_range(line, range, value_scalar, Some(2.0))
}
