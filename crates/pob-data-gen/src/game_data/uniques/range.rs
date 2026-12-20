//! Modifier range evaluation, stat-line combining, and Lua-compatible integer rounding helpers.

use pob_core::mod_scalability::{ModScalability, Roll, antonym};

/// Evaluates ranges in a crafted modifier line using `ModScalability` with fallback rounding.
pub(super) fn apply_mod_range(line: &str, range: f64, scalability: &ModScalability) -> String {
    if let Some(scaled) = scalability.apply_range(line, Roll::One(range), 1.0, 1.0) {
        return scaled;
    }
    fallback_apply_range(line, range)
}

fn fallback_apply_range(line: &str, range: f64) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while !rest.is_empty() {
        if let Some((consumed, replacement)) = eval_range_at(rest, range) {
            out.push_str(&replacement);
            rest = &rest[consumed..];
        } else if let Some(ch) = rest.chars().next() {
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    apply_negative_antonyms(&out)
}

fn eval_range_at(text: &str, range: f64) -> Option<(usize, String)> {
    let sign = text.chars().next().filter(|c| matches!(c, '+' | '-'));
    let open = usize::from(sign.is_some());
    let body = text.get(open..)?.strip_prefix('(')?;
    let end = body.find(')')?;
    let inside = &body[..end];
    let split = inside[1..].find('-')? + 1;
    let min: f64 = inside[..split].parse().ok()?;
    let max: f64 = inside[split + 1..].parse().ok()?;
    let mut val = range.mul_add(max - min, min);
    let decimals = decimal_places(&inside[..split]).max(decimal_places(&inside[split + 1..]));
    let factor = 10_f64.powi(decimals);
    val = (val * factor).round() / factor;
    if sign == Some('-') {
        val = -val;
    }
    let plus = if sign == Some('+') && val > 0.0 {
        "+"
    } else {
        ""
    };
    Some((open + end + 2, format!("{plus}{}", format_float(val))))
}

fn decimal_places(num: &str) -> i32 {
    num.split_once('.')
        .map_or(0, |(_, frac)| i32::try_from(frac.len()).unwrap_or(0))
}

fn format_float(val: f64) -> String {
    let text = format!("{val:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.to_owned()
}

fn apply_negative_antonyms(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(after_minus) = rest.strip_prefix('-')
            && let Some(pct_idx) = after_minus.find("% ")
            && after_minus[..pct_idx]
                .bytes()
                .all(|b| b.is_ascii_digit() || b == b'.')
            && pct_idx > 0
        {
            let after_pct = &after_minus[pct_idx + 2..];
            let word_len = after_pct
                .bytes()
                .take_while(u8::is_ascii_alphabetic)
                .count();
            if let Some(opp) = antonym(&after_pct[..word_len]) {
                out.push_str(&after_minus[..pct_idx]);
                out.push_str("% ");
                out.push_str(opp);
                rest = &after_pct[word_len..];
                continue;
            }
        }
        if let Some(ch) = rest.chars().next() {
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    out
}

/// Combines two modifier lines with the same `statOrder` by adding corresponding integer runs.
pub(super) fn combine_stat_lines(existing: &str, added: &str) -> String {
    let mut other_nums = added
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse::<u64>().ok());

    let mut out = String::with_capacity(existing.len());
    let bytes = existing.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let num: u64 = existing[start..i].parse().unwrap_or(0);
            let sum = num + other_nums.next().unwrap_or(0);
            out.push_str(&sum.to_string());
        } else {
            out.push(char::from(bytes[i]));
            i += 1;
        }
    }
    out
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Values are clamped to non-negative finite integers"
)]
pub(super) fn lua_round_u32(val: f64) -> u32 {
    if val <= 0.0 || !val.is_finite() {
        0
    } else {
        (val + 0.5).floor() as u32
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Values are clamped to non-negative finite integers"
)]
pub(super) fn floor_u32(val: f64) -> u32 {
    if val <= 0.0 || !val.is_finite() {
        0
    } else {
        val.floor() as u32
    }
}
