//! Range interpolation for item mod lines (`itemLib.applyRange` in upstream `ItemTools.lua`).
//!
//! This module follows the upstream fallback path, which `PoE 2` uses for lines without
//! scalability data. [`pob_core::mod_scalability`] has the other path.

use std::fmt::Write as _;

use pob_core::mod_scalability::antonym;

/// Default precision, in decimal places, for lines with decimals (`data.defaultHighPrecision`).
const DEFAULT_HIGH_PRECISION: i32 = 1;

/// Parses `-?\d+\.?\d*` at `pos`. Returns the value and the end index.
pub(super) fn parse_number(s: &[u8], pos: usize) -> Option<(f64, usize)> {
    let mut end = pos;
    if s.get(end) == Some(&b'-') {
        end += 1;
    }
    let digits_start = end;
    while s.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    if end == digits_start {
        return None;
    }
    if s.get(end) == Some(&b'.') {
        end += 1;
        while s.get(end).is_some_and(u8::is_ascii_digit) {
            end += 1;
        }
    }
    let text = std::str::from_utf8(s.get(pos..end)?).ok()?;
    Some((text.parse().ok()?, end))
}

/// A `(min-max)` range found in a line.
struct RangeMatch {
    /// Start of the match, including a leading sign.
    start: usize,
    /// End of the match.
    end: usize,
    /// Leading `+` or `-`, if any.
    sign: Option<u8>,
    min: f64,
    max: f64,
}

/// Parses `(min-max)` at `pos`, where `pos` points at `(`.
fn parse_range_at(s: &[u8], pos: usize) -> Option<(f64, f64, usize)> {
    if s.get(pos) != Some(&b'(') {
        return None;
    }
    let (min, after_min) = parse_number(s, pos + 1)?;
    if s.get(after_min) != Some(&b'-') {
        return None;
    }
    let (max, after_max) = parse_number(s, after_min + 1)?;
    (s.get(after_max) == Some(&b')')).then_some((min, max, after_max + 1))
}

/// Finds every `[+-]?(min-max)` range in `line`.
fn find_ranges(line: &str) -> Vec<RangeMatch> {
    let bytes = line.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let sign = bytes.get(i).copied().filter(|b| matches!(b, b'+' | b'-'));
        let open = if sign.is_some() { i + 1 } else { i };
        if let Some((min, max, end)) = parse_range_at(bytes, open) {
            found.push(RangeMatch {
                start: i,
                end,
                sign,
                min,
                max,
            });
            i = end;
        } else {
            i += 1;
        }
    }
    found
}

pub(super) fn has_range(line: &str) -> bool {
    let bytes = line.as_bytes();
    bytes
        .iter()
        .enumerate()
        .any(|(index, &byte)| byte == b'(' && parse_range_at(bytes, index).is_some())
}

/// Formats a number like Lua `tostring`: no trailing `.0`, at most 10 decimals.
fn fmt_num(value: f64) -> String {
    let rounded = (value * 1e10).round() / 1e10;
    let mut out = String::new();
    // Writing to a `String` cannot fail.
    let _ = write!(out, "{rounded}");
    if out == "-0" { "0".to_owned() } else { out }
}

/// Rounds half up, like `math.floor(x + 0.5)`.
fn round_half_up(value: f64, power: f64) -> f64 {
    (value * power + 0.5).floor() / power
}

/// Replaces every range by `resolve(match)`. Keeps a `+` sign only when the value is not negative.
fn replace_ranges(line: &str, mut resolve: impl FnMut(&RangeMatch) -> f64) -> String {
    let mut out = String::with_capacity(line.len());
    let mut last = 0;
    for m in find_ranges(line) {
        out.push_str(line.get(last..m.start).unwrap_or_default());
        let value = resolve(&m);
        if m.sign == Some(b'+') && value >= 0.0 {
            out.push('+');
        } else if m.sign == Some(b'-') {
            // Upstream keeps the sign text; the fallback pattern only consumes `+`.
            out.push('-');
        }
        out.push_str(&fmt_num(value));
        last = m.end;
    }
    out.push_str(line.get(last..).unwrap_or_default());
    out
}

/// Appends the character at byte index `i` to `out` and returns the next index.
fn push_char(out: &mut String, line: &str, i: usize) -> usize {
    let len = line
        .get(i..)
        .and_then(|r| r.chars().next())
        .map_or(1, char::len_utf8);
    out.push_str(line.get(i..i + len).unwrap_or_default());
    i + len
}

/// Rewrites `-N% word` into `N% antonym` when the word has an antonym.
fn apply_antonyms(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < bytes.len() {
        if let Some(len) = antonym_match_len(line, i)
            && let Some(rest) = line.get(i + 1..i + len)
            && let Some((num, word)) = rest.split_once("% ")
            && let Some(anti) = antonym(word)
        {
            out.push_str(num);
            out.push_str("% ");
            out.push_str(anti);
            i += len;
            continue;
        }
        i = push_char(&mut out, line, i);
    }
    out
}

/// Returns the length of a `-<digits>% <letters>` match at `i`, if there is one.
fn antonym_match_len(line: &str, i: usize) -> Option<usize> {
    let bytes = line.as_bytes();
    if bytes.get(i) != Some(&b'-') {
        return None;
    }
    let mut j = i + 1;
    while bytes.get(j).is_some_and(u8::is_ascii_digit) {
        j += 1;
    }
    if j == i + 1 || bytes.get(j) != Some(&b'%') || bytes.get(j + 1) != Some(&b' ') {
        return None;
    }
    j += 2;
    let word_start = j;
    while bytes.get(j).is_some_and(u8::is_ascii_alphabetic) {
        j += 1;
    }
    (j > word_start).then_some(j - i)
}

fn is_one(value: f64) -> bool {
    (value - 1.0).abs() < f64::EPSILON
}

/// Scales numbers in `line`. Matches upstream `itemLib.applyValueScalar`.
fn apply_value_scalar(
    line: &str,
    (scalar, base_scalar): (f64, f64),
    count: usize,
    precision: Option<i32>,
) -> String {
    if is_one(scalar) && is_one(base_scalar) {
        return line.to_owned();
    }
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let (mut i, mut done) = (0, 0);
    while i < bytes.len() {
        let digit_run = bytes.get(i).is_some_and(u8::is_ascii_digit) && done < count;
        let Some((value, end)) = digit_run.then(|| parse_number(bytes, i)).flatten() else {
            i = push_char(&mut out, line, i);
            continue;
        };
        let value = if is_one(base_scalar) {
            value
        } else {
            round_half_up(value * base_scalar, 10f64.powi(precision.unwrap_or(0)))
        };
        let is_decimal = line.get(i..end).is_some_and(|t| t.contains('.'));
        let next = bytes.get(end).copied();
        if let Some(p) = precision {
            let power = 10f64.powi(p);
            out.push_str(&fmt_num((value * scalar * power).floor() / power));
        } else if next.is_some() && !is_decimal {
            out.push_str(&fmt_num((value * scalar + 0.001).floor()));
        } else {
            out.push_str(line.get(i..end).unwrap_or_default());
        }
        done += 1;
        i = end;
    }
    out
}

/// Returns `true` when the line contains a number with decimals (`%d+%.`).
fn has_decimals(line: &str) -> bool {
    line.as_bytes()
        .windows(2)
        .any(|w| w.first().is_some_and(u8::is_ascii_digit) && w.get(1) == Some(&b'.'))
}

/// Counts the numbers a value scalar applies to: the ranges, or one number of a plain line.
fn scalable_count(ranges: usize, line: &str) -> usize {
    if ranges > 0 {
        return ranges;
    }
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let Some((_, end)) = bytes
            .get(i)
            .is_some_and(u8::is_ascii_digit)
            .then(|| parse_number(bytes, i))
            .flatten()
        else {
            i += 1;
            continue;
        };
        let after = bytes.get(end..).unwrap_or_default();
        let after = after.strip_prefix(b"%").unwrap_or(after);
        if after.first() == Some(&b' ') {
            return 1;
        }
        i = end;
    }
    0
}

/// Applies a roll `range` (0 to 1) and a `value_scalar` to the ranges of a mod line.
///
/// Handles `(min-max)`, `(min-max) to (min-max)`, and signed ranges. `increased` and `reduced`
/// swap when the result is negative. `value_scalar` models quality and magnitude effects.
#[must_use]
pub fn apply_range(line: &str, range: f64, value_scalar: f64) -> String {
    apply_corrupted_range(line, range, value_scalar, 1.0)
}

/// Applies a roll like [`apply_range`], with the factor of a corrupted value.
#[must_use]
pub fn apply_corrupted_range(
    line: &str,
    range: f64,
    value_scalar: f64,
    base_scalar: f64,
) -> String {
    let ranges = find_ranges(line);
    let interpolate = |m: &RangeMatch| m.min + range * (m.max - m.min);
    let mut precision_same = true;
    let test_line = replace_ranges(line, |m| {
        let value = interpolate(m);
        let rounded = round_half_up(value, 1.0);
        if (rounded - value).abs() > f64::EPSILON {
            precision_same = false;
        }
        rounded
    });
    if precision_same && is_one(value_scalar) && is_one(base_scalar) {
        return apply_antonyms(&test_line);
    }
    let precision = has_decimals(line).then_some(DEFAULT_HIGH_PRECISION);
    let power = 10f64.powi(precision.unwrap_or(0));
    let resolved = replace_ranges(line, |m| round_half_up(interpolate(m), power));
    let resolved = apply_antonyms(&resolved);
    let count = scalable_count(ranges.len(), &resolved);
    apply_value_scalar(&resolved, (value_scalar, base_scalar), count, precision)
}
