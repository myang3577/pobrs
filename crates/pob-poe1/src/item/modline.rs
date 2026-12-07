//! Mod line decoration: `{...}` prefixes, `(flag)` suffixes, advanced copy headers, and
//! `value(min-max)` rolls.

use std::fmt::Write;

use super::scan::{
    ValueRangeToken, find_value_ranges, rewrite_with, round, scan_number, starts_number,
};
use super::text::spec_to_number;
use super::types::ItemModTags;

/// Item-level facts learned while reading `{...}` tags.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct TagEffects {
    /// A `{range:}` tag marks the text as advanced copy.
    pub(super) advanced_copy: bool,
    /// A `{version:}` or `{group:}` tag turns on variant groups.
    pub(super) uses_variant_groups: bool,
}

/// Sets a line flag by its lower case name. Returns false for unknown names.
pub(super) fn set_flag(tags: &mut ItemModTags, name: &str) -> bool {
    let slot = match name {
        "crafted" => &mut tags.crafted,
        "crucible" => &mut tags.crucible,
        "custom" => &mut tags.custom,
        "disabled" => &mut tags.disabled,
        "eater" => &mut tags.eater,
        "enchant" => &mut tags.enchant,
        "exarch" => &mut tags.exarch,
        "fractured" => &mut tags.fractured,
        "implicit" => &mut tags.implicit,
        "scourge" => &mut tags.scourge,
        "synthesis" => &mut tags.synthesis,
        "mutated" => &mut tags.mutated,
        "unscalable" => &mut tags.unscalable,
        "prefix" => &mut tags.prefix,
        "suffix" => &mut tags.suffix,
        "unveiled" => &mut tags.unveiled,
        "vestigial" => &mut tags.vestigial,
        _ => return false,
    };
    *slot = true;
    true
}

/// Collects the digit runs of `val` (`gmatch("%d+")`).
fn digit_runs(val: &str) -> Vec<u32> {
    let mut out = Vec::new();
    let mut current = String::new();
    for c in val.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() {
            current.push(c);
        } else if !current.is_empty() {
            if let Ok(n) = current.parse() {
                out.push(n);
            }
            current.clear();
        }
    }
    out
}

/// Applies one `{key:value}` tag.
fn apply_brace_tag(key: &str, val: &str, tags: &mut ItemModTags, effects: &mut TagEffects) {
    match key {
        "variant" => tags.variant = Some(digit_runs(val)),
        "version" => {
            tags.version = Some(digit_runs(val));
            effects.uses_variant_groups = true;
        }
        "group" => {
            tags.group = Some(digit_runs(val).into_iter().filter(|g| *g > 0).collect());
            effects.uses_variant_groups = true;
        }
        "tags" => tags.tags.extend(
            val.split(|c: char| !(c.is_ascii_alphabetic() || c == '_'))
                .filter(|t| !t.is_empty())
                .map(str::to_owned),
        ),
        "modGroup" => tags.mod_group = Some(val.to_owned()),
        "range" => {
            effects.advanced_copy = true;
            tags.range = spec_to_number(val).filter(|_| val.parse::<f64>().is_ok());
        }
        "corruptedRange" => tags.corrupted_range = val.parse().ok(),
        other => {
            set_flag(tags, other);
        }
    }
}

/// Removes `{key:value}` groups from the line and records them (`gsub("{(%a*):?([^}]*)}")`).
pub(super) fn extract_brace_tags(line: &str, tags: &mut ItemModTags) -> (String, TagEffects) {
    let mut effects = TagEffects::default();
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('{') {
        let Some(len) = rest[open + 1..].find('}') else {
            break;
        };
        out.push_str(&rest[..open]);
        let inner = &rest[open + 1..open + 1 + len];
        let key_len = inner.bytes().take_while(u8::is_ascii_alphabetic).count();
        let after_key = &inner[key_len..];
        let val = after_key.strip_prefix(':').unwrap_or(after_key);
        apply_brace_tag(&inner[..key_len], val, tags, &mut effects);
        rest = &rest[open + len + 2..];
    }
    out.push_str(rest);
    (out, effects)
}

/// Removes ` (word)` suffixes and records known flags (`gsub(" %((%l+)%)")`).
pub(super) fn strip_flag_suffixes(line: &str, tags: &mut ItemModTags) -> String {
    rewrite_with(
        line,
        |b| b == b' ',
        |s, i, _| {
            let bytes = s.as_bytes();
            if bytes.get(i + 1) != Some(&b'(') {
                return None;
            }
            let word_len = bytes[i + 2..]
                .iter()
                .take_while(|b| b.is_ascii_lowercase())
                .count();
            if word_len == 0 || bytes.get(i + 2 + word_len) != Some(&b')') {
                return None;
            }
            set_flag(tags, &s[i + 2..i + 2 + word_len]);
            Some(i + word_len + 3)
        },
    )
}

/// Turns `10(10)` into `10` (fixed-value advanced copy form).
pub(super) fn strip_fixed_base_values(line: &str) -> String {
    rewrite_with(line, starts_number, |s, i, out| {
        let bytes = s.as_bytes();
        let end = scan_number(s, i).filter(|end| bytes.get(*end) == Some(&b'('))?;
        let inner_end = scan_number(s, end + 1).filter(|e| bytes.get(*e) == Some(&b')'))?;
        out.push_str(&s[i..end]);
        Some(inner_end + 1)
    })
}

/// Removes balanced `(...)` groups that hold a dash but no digit, with their leading space.
fn strip_enum_ranges(line: &str) -> String {
    rewrite_with(
        line,
        |b| b == b'(',
        |s, i, out| {
            let close = balanced_close(s.as_bytes(), i)?;
            let group = &s[i..=close];
            if !group.contains('-') || group.bytes().any(|b| b.is_ascii_digit()) {
                return None;
            }
            out.truncate(out.trim_end().len());
            Some(close + 1)
        },
    )
}

/// Finds the matching `)` for the `(` at `open` (`%b()`).
fn balanced_close(bytes: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0_u32;
    for (offset, b) in bytes[open..].iter().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

fn num(text: &str) -> f64 {
    text.parse().unwrap_or(0.0)
}

/// Rolls found while reading `value(min-max)` text.
struct RollScan {
    best_delta: f64,
    best_range: f64,
    first_roll: Option<f64>,
    independent: bool,
}

impl RollScan {
    fn record(&mut self, delta: f64, roll: f64) {
        if self
            .first_roll
            .is_some_and(|first| (first - roll).abs() > f64::EPSILON)
        {
            self.independent = true;
        }
        self.first_roll.get_or_insert(roll);
        if delta > self.best_delta {
            self.best_range = roll;
            self.best_delta = delta;
        }
    }

    fn best_in_unit_range(&self) -> bool {
        (0.0..=1.0).contains(&self.best_range)
    }
}

/// Orders the bounds of a range so the minimum comes first.
fn ordered_bounds<'a>(token: &ValueRangeToken<'a>) -> (&'a str, &'a str) {
    if num(token.min) > num(token.max) {
        (token.max, token.min)
    } else {
        (token.min, token.max)
    }
}

/// Roll position of the value inside its range. Fixed ranges count as 0.5.
fn roll_position(value: &str, min: &str, max: &str) -> (f64, f64) {
    let delta = num(max) - num(min);
    let roll = if delta > 0.0 {
        round((num(value) - num(min)) / delta, 6)
    } else {
        0.5
    };
    (delta, roll)
}

/// Converts `value(min-max)` into `(min-max)` text and a roll position.
///
/// Lines where each range was rolled independently keep only the rolled values.
pub(super) fn extract_rolled_ranges(line: &str, tags: &mut ItemModTags) -> String {
    let source = strip_enum_ranges(line);
    let mut current = source.clone();
    let mut scan = RollScan {
        best_delta: -1.0,
        best_range: -1.0,
        first_roll: None,
        independent: false,
    };
    let tokens = find_value_ranges(&source);
    for token in &tokens {
        let (min, max) = ordered_bounds(token);
        let (delta, roll) = roll_position(token.value, min, max);
        scan.record(delta, roll);
        let original = format!("{}({}-{})", token.value, token.min, token.max);
        let replacement = if scan.best_in_unit_range() {
            let plus = if num(token.value) < 0.0 { "+" } else { "" };
            format!("{plus}({min}-{max})")
        } else {
            token.value.to_owned()
        };
        current = current.replace(&original, &replacement);
    }
    if scan.independent {
        return drop_ranges(&source, &tokens_to_spans(&source));
    }
    if scan.best_in_unit_range() {
        tags.range = Some(scan.best_range);
        tags.range_from_value = true;
    }
    current
}

fn tokens_to_spans(source: &str) -> Vec<(usize, usize, usize)> {
    find_value_ranges(source)
        .iter()
        .map(|t| (t.start, t.start + t.value.len(), t.end))
        .collect()
}

/// Keeps the rolled value of each `value(min-max)` span and drops the range.
fn drop_ranges(source: &str, spans: &[(usize, usize, usize)]) -> String {
    let mut out = String::with_capacity(source.len());
    let mut pos = 0;
    for &(start, value_end, end) in spans {
        out.push_str(&source[pos..start]);
        out.push_str(&source[start..value_end]);
        pos = end;
    }
    out.push_str(&source[pos..]);
    out
}

/// The parts of an advanced copy header (`{ Prefix Modifier "X" - Life }`).
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Header {
    /// Text before the tag list, for example `Prefix Modifier "X" (Tier: 1)`.
    pub(super) full_mod_name: String,
    /// Comma separated mod tags.
    pub(super) mod_tags: Option<String>,
}

/// Parses an advanced copy header line. Returns `None` when the line does not fit any form.
pub(super) fn parse_header(line: &str) -> Option<Header> {
    let inner = line.strip_prefix("{ ")?.strip_suffix('}')?;
    if let Some(p) = inner.find(" - ")
        && let Some(q) = inner[p + 3..].find("  - ")
    {
        return Some(Header {
            full_mod_name: inner[..p].to_owned(),
            mod_tags: Some(inner[p + 3..p + 3 + q].to_owned()),
        });
    }
    let body = inner.strip_suffix(' ')?;
    match body.find(" - ") {
        Some(p) => Some(Header {
            full_mod_name: body[..p].to_owned(),
            mod_tags: Some(body[p + 3..].to_owned()),
        }),
        None => Some(Header {
            full_mod_name: body.to_owned(),
            mod_tags: None,
        }),
    }
}

/// Builds the `{flag}` prefix text for a header (`possibleLineFlags` and friends).
pub(super) fn header_line_prefix(header: &Header) -> String {
    let mut prefix = String::new();
    let name = header.full_mod_name.replace("Foulborn", "Mutated");
    if let Some(pos) = name.rfind("Modifier") {
        for word in name[..pos]
            .split(|c: char| !c.is_ascii_alphabetic())
            .filter(|w| !w.is_empty())
        {
            let lower = word.to_ascii_lowercase();
            let mut probe = ItemModTags::default();
            if set_flag(&mut probe, &lower) {
                let _ = write!(prefix, "{{{lower}}}");
            }
        }
    }
    if header
        .full_mod_name
        .starts_with("Allocated Crucible Passive Skill")
    {
        prefix.push_str("{crucible}");
    }
    if let Some(tags) = header.mod_tags.as_deref().filter(|t| !t.is_empty()) {
        let compact: String = tags.to_lowercase().split_whitespace().collect();
        let _ = write!(prefix, "{{tags:{compact}}}");
    }
    prefix
}
