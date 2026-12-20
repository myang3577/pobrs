//! Formats stat ranges using parsed `.csd` descriptors, matching upstream `Export/statdesc.lua`.

use std::collections::{BTreeSet, HashMap};

use pob_core::Game;

use super::csd::{Descriptor, StatDescriptorTable, Variant};
use super::csd_ops::apply_op;

/// A `(min, max)` stat value range before description formatting.
#[derive(Debug, Clone, Copy)]
pub(in crate::extract) struct StatRange {
    pub(in crate::extract) min: f64,
    pub(in crate::extract) max: f64,
}

/// Optional lookup tables used by `mod_value_to_item_class` and `PoE` 1 formatter functions.
#[derive(Default)]
pub(in crate::extract) struct FormatterLookups {
    pub(in crate::extract) item_classes: Vec<String>,
    pub(in crate::extract) poe1_formatters: HashMap<String, Vec<String>>,
}

/// Result of describing a set of stats.
pub(in crate::extract) struct DescribedStats {
    pub(in crate::extract) lines: Vec<String>,
    pub(in crate::extract) orders: Vec<f64>,
}

/// Transformed stat range and format specifier after `.csd` formatting (`LegionPassives.lua`).
#[derive(Debug, Clone, Copy)]
pub(in crate::extract) struct FormattedStat {
    pub(in crate::extract) min: f64,
    pub(in crate::extract) max: f64,
    pub(in crate::extract) fmt: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub(in crate::extract) enum NumFmt {
    Int,
    General,
    TwoPlaces,
}

impl NumFmt {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Int => "d",
            Self::General => "g",
            Self::TwoPlaces => ".2f",
        }
    }
}

#[derive(Debug, Clone)]
pub(in crate::extract) enum Val {
    Num { min: f64, max: f64, fmt: NumFmt },
    Text(String),
}

impl Val {
    fn format_range(&self, sign: Option<char>) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Num { min, max, fmt } => {
                if (*min - *max).abs() == 0.0 {
                    return format_num(*min, *fmt, sign);
                }
                match sign {
                    Some('+' | '-') if *max < 0.0 => format!(
                        "-({}-{})",
                        format_num(-*min, *fmt, None),
                        format_num(-*max, *fmt, None)
                    ),
                    Some('+' | '-') => format!(
                        "+({}-{})",
                        format_num(*min, *fmt, None),
                        format_num(*max, *fmt, None)
                    ),
                    _ => format!(
                        "({}-{})",
                        format_num(*min, *fmt, None),
                        format_num(*max, *fmt, None)
                    ),
                }
            }
        }
    }
}

/// Describes `stats` using `table`, returning output lines and their descriptor orders.
pub(in crate::extract) fn describe_stats(
    table: &StatDescriptorTable,
    stats: &HashMap<String, StatRange>,
    lookups: &FormatterLookups,
) -> DescribedStats {
    describe_stats_with_updates(table, stats, lookups, None)
}

/// Describes `stats` using `table` and records transformed stat ranges and formats for each stat
/// processed by a matching descriptor (mirroring Lua `describeStats` mutating `stats[id]`).
pub(in crate::extract) fn describe_stats_with_formatted(
    table: &StatDescriptorTable,
    stats: &HashMap<String, StatRange>,
    lookups: &FormatterLookups,
) -> (DescribedStats, HashMap<String, FormattedStat>) {
    let mut formatted = HashMap::new();
    let described = describe_stats_with_updates(table, stats, lookups, Some(&mut formatted));
    (described, formatted)
}

fn describe_stats_with_updates(
    table: &StatDescriptorTable,
    stats: &HashMap<String, StatRange>,
    lookups: &FormatterLookups,
    mut formatted: Option<&mut HashMap<String, FormattedStat>>,
) -> DescribedStats {
    let active = active_descriptors(table, stats);
    let mut lines = Vec::new();
    let mut orders = Vec::new();
    for (_, idx) in active {
        describe_one(
            table.game,
            &table.descriptors[idx],
            stats,
            lookups,
            &mut lines,
            &mut orders,
            formatted.as_deref_mut(),
        );
    }
    DescribedStats { lines, orders }
}

fn active_descriptors(
    table: &StatDescriptorTable,
    stats: &HashMap<String, StatRange>,
) -> BTreeSet<(u32, usize)> {
    let mut out = BTreeSet::new();
    for (stat_id, range) in stats {
        if (range.min != 0.0 || range.max != 0.0)
            && let Some(&idx) = table.by_stat.get(stat_id)
            && !table.descriptors[idx].stats.is_empty()
        {
            out.insert((table.descriptors[idx].order, idx));
        }
    }
    out
}

fn describe_one(
    game: Game,
    descriptor: &Descriptor,
    stats: &HashMap<String, StatRange>,
    lookups: &FormatterLookups,
    lines: &mut Vec<String>,
    orders: &mut Vec<f64>,
    formatted: Option<&mut HashMap<String, FormattedStat>>,
) {
    let mut ranges: Vec<StatRange> = descriptor
        .stats
        .iter()
        .map(|id| {
            stats
                .get(id)
                .copied()
                .unwrap_or(StatRange { min: 0.0, max: 0.0 })
        })
        .collect();
    let Some(variant) = find_matching_variant(&descriptor.variants, &mut ranges) else {
        return;
    };
    let mut vals: Vec<Val> = ranges
        .into_iter()
        .map(|r| Val::Num {
            min: r.min,
            max: r.max,
            fmt: NumFmt::Int,
        })
        .collect();
    for op in &variant.ops {
        apply_op(game, op, &mut vals, lookups);
    }
    if let Some(out) = formatted {
        for (stat_id, val) in descriptor.stats.iter().zip(&vals) {
            if stats.contains_key(stat_id)
                && let Val::Num { min, max, fmt } = *val
            {
                out.insert(
                    stat_id.clone(),
                    FormattedStat {
                        min,
                        max,
                        fmt: fmt.as_str(),
                    },
                );
            }
        }
    }
    let filled = fill_placeholders(&variant.text, &vals, game);
    let mut order = f64::from(descriptor.order);
    for part in filled.split("\\n").filter(|p| !p.is_empty()) {
        let line = if game == Game::Poe2 {
            sanitise_text(part)
        } else {
            part.to_owned()
        };
        lines.push(line);
        orders.push(order);
        order += 0.1;
    }
}

fn find_matching_variant<'a>(
    variants: &'a [Variant],
    ranges: &mut [StatRange],
) -> Option<&'a Variant> {
    if let Some(found) = match_limit(variants, ranges) {
        return Some(found);
    }
    let mut adjusted_min = vec![false; ranges.len()];
    let mut adjusted_max = vec![false; ranges.len()];
    for (i, range) in ranges.iter_mut().enumerate() {
        if range.min == 0.0 && range.max > 0.0 {
            range.min = 1.0;
            adjusted_min[i] = true;
        } else if range.min < 0.0 && range.max == 0.0 {
            range.max = -1.0;
            adjusted_max[i] = true;
        }
    }
    let found = match_limit(variants, ranges);
    for (i, range) in ranges.iter_mut().enumerate() {
        if adjusted_min[i] {
            range.min = 0.0;
        }
        if adjusted_max[i] {
            range.max = 0.0;
        }
    }
    found
}

fn match_limit<'a>(variants: &'a [Variant], ranges: &[StatRange]) -> Option<&'a Variant> {
    variants.iter().find(|variant| {
        variant
            .limits
            .iter()
            .enumerate()
            .all(|(i, limit)| limit.matches(ranges.get(i).map_or(0.0, |r| r.min)))
    })
}

/// Lua `round(val, dec)` from `Modules/Common.lua`.
pub(in crate::extract) fn lua_round(val: f64, dec: Option<i32>) -> f64 {
    match dec {
        Some(places) => {
            let factor = 10_f64.powi(places);
            (val * factor + 0.5).floor() / factor
        }
        None => (val + 0.5).floor(),
    }
}

fn fill_placeholders(template: &str, vals: &[Val], game: Game) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(pos) = rest.find(['{', '%']) {
        out.push_str(&rest[..pos]);
        rest = &rest[pos..];
        let consumed = consume_token(rest, vals, game, &mut out);
        rest = &rest[consumed..];
    }
    out.push_str(rest);
    out
}

fn consume_token(rest: &str, vals: &[Val], game: Game, out: &mut String) -> usize {
    if rest.starts_with("%%") {
        out.push('%');
        return 2;
    }
    if rest.starts_with('%') {
        out.push('%');
        return 1;
    }
    if let Some((val_idx, sign, consumed)) = parse_placeholder(rest, game) {
        if let Some(val) = vals.get(val_idx) {
            out.push_str(&val.format_range(sign));
        }
        return consumed;
    }
    out.push('{');
    1
}

/// Parses `{N}`, `{}`, or `{N?:[+-]?d?}` matching upstream `Export/statdesc.lua`.
fn parse_placeholder(rest: &str, game: Game) -> Option<(usize, Option<char>, usize)> {
    let end = rest.find('}')?;
    let inner = &rest[1..end];
    if inner.is_empty() {
        return Some((0, None, end + 1));
    }
    if inner.len() == 1 && inner.as_bytes()[0].is_ascii_digit() {
        return Some((usize::from(inner.as_bytes()[0] - b'0'), None, end + 1));
    }
    let (idx_part, spec) = inner.split_once(':')?;
    let idx = if idx_part.is_empty() {
        0
    } else if idx_part.len() == 1 && idx_part.as_bytes()[0].is_ascii_digit() {
        usize::from(idx_part.as_bytes()[0] - b'0')
    } else {
        return None;
    };
    let sign = match spec {
        "" | "d" => None,
        "+" | "+d" => Some('+'),
        "-" | "-d" if game == Game::Poe2 => Some('-'),
        _ => return None,
    };
    Some((idx, sign, end + 1))
}

fn format_num(value: f64, fmt: NumFmt, sign: Option<char>) -> String {
    let text = match fmt {
        NumFmt::Int => format_int(value),
        NumFmt::General => format_general(value, 6),
        NumFmt::TwoPlaces => format!("{value:.2}"),
    };
    if sign == Some('+') && !text.starts_with('-') {
        format!("+{text}")
    } else {
        text
    }
}

fn format_int(value: f64) -> String {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Lua %d truncates finite stat values to integer"
    )]
    let truncated = value.trunc() as i64;
    truncated.to_string()
}

fn format_general(value: f64, precision: usize) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    let scientific = format!("{value:.*e}", precision - 1);
    let (mantissa, exp_str) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exp: i32 = exp_str.parse().unwrap_or(0);
    let max_exp = i32::try_from(precision).unwrap_or(6);
    if exp < -4 || exp >= max_exp {
        let sign = if exp < 0 { '-' } else { '+' };
        format!(
            "{}e{sign}{:02}",
            trim_fraction(mantissa),
            exp.unsigned_abs()
        )
    } else {
        let places = usize::try_from(max_exp - 1 - exp).unwrap_or(0);
        trim_fraction(&format!("{value:.places$}")).to_owned()
    }
}

fn trim_fraction(text: &str) -> &str {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        text
    }
}

/// Ports `sanitiseText` from upstream `PoE` 2 `Modules/Common.lua`.
pub(in crate::extract) fn sanitise_text(text: &str) -> String {
    if !text.bytes().any(|b| b >= 128 || b == b'<') {
        return text.to_owned();
    }
    let no_tags = strip_balanced_angle_brackets(text);
    let replaced = no_tags
        .replace(
            [
                '\u{2010}', '\u{2011}', '\u{2012}', '\u{2013}', '\u{2014}', '\u{2015}', '\u{2212}',
            ],
            "-",
        )
        .replace("\u{2022} ", "")
        .replace('\u{2022}', "")
        .replace('\u{00E4}', "a")
        .replace(['\u{00F6}', '\u{00F3}'], "o")
        .replace('\u{00ED}', "i");
    replaced
        .as_bytes()
        .iter()
        .map(|&b| if b >= 128 { '?' } else { char::from(b) })
        .collect()
}

fn strip_balanced_angle_brackets(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut depth = 0usize;
    for ch in text.chars() {
        match ch {
            '<' => depth += 1,
            '>' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_ranges_and_signed_placeholders() {
        let vals = [
            Val::Num {
                min: 10.0,
                max: 20.0,
                fmt: NumFmt::Int,
            },
            Val::Num {
                min: -15.0,
                max: -5.0,
                fmt: NumFmt::Int,
            },
        ];
        assert_eq!(
            fill_placeholders(
                "{0:+d} to maximum Life and {1:+d}%% Cold",
                &vals,
                Game::Poe2
            ),
            "+(10-20) to maximum Life and -(15-5)% Cold"
        );
    }

    #[test]
    fn sanitises_unicode_and_angle_tags() {
        assert_eq!(
            sanitise_text("<default>M\u{00F6}bius \u{2013} 5"),
            "Mobius - 5"
        );
    }
}
