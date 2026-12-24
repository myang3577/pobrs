//! Existing item modifier pattern normalization and affix slot occupancy analysis.

use std::collections::{BTreeMap, HashSet};

use pob_core::Game;
use pob_craft::item::{Rarity, slot_limits};
use pob_data_gen::game_data::{AffixSource, AffixType, BaseItemDef, ItemAffixDef};
use pob_poe2::item::{ModLine, parse_mod_line};

use crate::build_state::items::craft::TaggedModLine;

#[cfg(test)]
mod tests;

/// Matched affix counts and active mutual-exclusion groups on an item.
pub(in crate::build_state::items::craft) struct ExistingModSummary<'a> {
    /// Matched explicit, crafted, or fractured prefix count.
    pub(in crate::build_state::items::craft) prefix_count: usize,
    /// Matched explicit, crafted, or fractured suffix count.
    pub(in crate::build_state::items::craft) suffix_count: usize,
    /// Mutual-exclusion modifier group keys already present on the item.
    pub(in crate::build_state::items::craft) active_groups: Vec<String>,
    /// Matched prefixes and suffixes, one for each group, in item text order.
    pub(in crate::build_state::items::craft) affixes: Vec<MatchedAffix<'a>>,
}

/// A prefix or a suffix that the lines of an item match.
pub(in crate::build_state::items::craft) struct MatchedAffix<'a> {
    pub(in crate::build_state::items::craft) affix: &'a ItemAffixDef,
    /// Whether a line of the affix is fractured.
    pub(in crate::build_state::items::craft) fractured: bool,
    /// The positions of the lines of the affix in the modifier lines that matched it.
    pub(in crate::build_state::items::craft) lines: Vec<usize>,
}

impl MatchedAffix<'_> {
    /// Whether the values of its lines in `lines` are in the ranges of the affix. The value of 2
    /// affixes in one line, or of an affix that another modifier scales, can be out of them.
    pub(super) fn has_values_of(&self, lines: &[(TaggedModLine, Option<(usize, String)>)]) -> bool {
        let ranges: Vec<_> = self
            .affix
            .lines
            .iter()
            .map(|line| parse_mod_pattern(line))
            .collect();
        self.lines.iter().all(|&at| {
            let line = parse_mod_pattern(&lines[at].0.text);
            ranges.iter().any(|range| line_matches(&line, range, true))
        })
    }
}

pub(super) struct ParsedPattern {
    pattern: String,
    /// The first and the last value of each number, as the line writes them. The affix line
    /// `-(35-25) Physical Damage taken` starts with the higher one.
    ranges: Vec<(f64, f64)>,
    /// The value of each number, or `None` for a range without a value.
    values: Vec<Option<f64>>,
}

struct EligibleLine {
    /// Position in the modifier lines.
    position: usize,
    is_crafted: bool,
    is_fractured: bool,
    parsed: ParsedPattern,
}

struct CandidatePattern<'a> {
    affix: &'a ItemAffixDef,
    lines: Vec<ParsedPattern>,
}

struct AdvancedHeader {
    group_id: usize,
    affix_type: AffixType,
    affix_name: Option<String>,
    is_crafted: bool,
}

/// Returns the mutual-exclusion group key for `affix`, falling back to its unique ID.
pub(in crate::build_state::items::craft) fn affix_group_key(affix: &ItemAffixDef) -> &str {
    if affix.group.is_empty() {
        &affix.id
    } else {
        &affix.group
    }
}

/// Computes `(max_prefixes, max_suffixes)` for an item's game, rarity, base, and corruption state.
///
/// Matches upstream `Item.lua`: corrupted rare `PoE` 1 Abyss jewels allow 3 prefixes and
/// 3 suffixes (6 total) instead of the standard 2/2 jewel limit.
pub(in crate::build_state::items::craft) fn affix_slot_limits(
    game: Game,
    rarity: &str,
    base: &BaseItemDef,
    corrupted: bool,
) -> (usize, usize) {
    let rarity = match rarity {
        "MAGIC" => Rarity::Magic,
        "RARE" => Rarity::Rare,
        _ => return (0, 0),
    };
    let [prefixes, suffixes] = slot_limits(game, base, rarity, corrupted);
    (usize::from(prefixes), usize::from(suffixes))
}

/// Normalizes a modifier line by replacing numbers, `(min-max)` ranges, and advanced-copy
/// `value(min-max)` tokens with `#`, capturing the range and the value of each placeholder.
pub(super) fn parse_mod_pattern(line: &str) -> ParsedPattern {
    let mut pattern = String::with_capacity(line.len());
    let mut ranges = Vec::new();
    let mut values = Vec::new();
    let mut rest = line;
    while let Some(ch) = rest.chars().next() {
        if let Some((range, tail)) = take_paren_range(rest) {
            pattern.push('#');
            ranges.push(range);
            values.push(None);
            rest = tail;
        } else if ch.is_ascii_digit() {
            let (val, after_num) = take_leading_number(rest);
            pattern.push('#');
            values.push(Some(val));
            if let Some((range, tail)) = take_paren_range(after_num) {
                // Advanced copy format (`+400(301-400)`) collapses to one `#` with its tier range.
                ranges.push(range);
                rest = tail;
            } else {
                ranges.push((val, val));
                rest = after_num;
            }
        } else {
            pattern.push(ch.to_ascii_lowercase());
            rest = &rest[ch.len_utf8()..];
        }
    }
    ParsedPattern {
        pattern,
        ranges,
        values,
    }
}

fn take_paren_range(text: &str) -> Option<((f64, f64), &str)> {
    let after = text.strip_prefix('(')?;
    let (inside, tail) = after.split_once(')')?;
    let range = parse_numeric_range(inside)?;
    Some((range, tail))
}

fn parse_numeric_range(text: &str) -> Option<(f64, f64)> {
    let search_from = usize::from(text.starts_with(['+', '-']));
    let offset = text[search_from..].find('-')?;
    let split = search_from + offset;
    let lo = text[..split].parse::<f64>().ok()?;
    let hi = text[split + 1..].parse::<f64>().ok()?;
    (lo.is_finite() && hi.is_finite()).then_some((lo, hi))
}

fn take_leading_number(text: &str) -> (f64, &str) {
    let mut rest = text.trim_start_matches(|c: char| c.is_ascii_digit());
    if let Some(after_dot) = rest.strip_prefix('.')
        && after_dot.starts_with(|c: char| c.is_ascii_digit())
    {
        rest = after_dot.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    let val = text[..text.len() - rest.len()]
        .parse::<f64>()
        .unwrap_or(0.0);
    (val, rest)
}

fn ranges_fit(line_ranges: &[(f64, f64)], candidate_ranges: &[(f64, f64)]) -> bool {
    const EPS: f64 = 1e-6;
    line_ranges.len() == candidate_ranges.len()
        && line_ranges
            .iter()
            .zip(candidate_ranges)
            .all(|(&(a, b), &(c, d))| a.min(b) >= c.min(d) - EPS && a.max(b) <= c.max(d) + EPS)
}

/// Returns the groups of the `candidates` whose lines are all in `lines`.
pub(in crate::build_state::items::craft) fn groups_of_lines<'a>(
    lines: &[ModLine],
    candidates: &[&'a ItemAffixDef],
) -> HashSet<&'a str> {
    let lines: Vec<_> = lines
        .iter()
        .map(|line| parse_mod_pattern(&line.line))
        .collect();
    candidates
        .iter()
        .filter(|affix| {
            affix.lines.iter().all(|text| {
                let candidate = parse_mod_pattern(text);
                lines
                    .iter()
                    .any(|line| line_matches(line, &candidate, true))
            })
        })
        .map(|affix| affix_group_key(affix))
        .collect()
}

/// The position and the range of each value of the parsed affix line that rolls.
fn rolled_ranges(affix: &ParsedPattern) -> impl Iterator<Item = (usize, (f64, f64))> {
    let ranges = affix.ranges.iter().copied().enumerate();
    ranges.filter(|(_, (first, last))| (last - first).abs() > f64::EPSILON)
}

/// The number of values of `affix_line`, an affix line of the game data, that roll.
pub(in crate::build_state::items::craft) fn roll_count(affix_line: &str) -> usize {
    rolled_ranges(&parse_mod_pattern(affix_line)).count()
}

/// The roll of each range of `affix_line`, an affix line of the game data, in item line `raw`: its
/// `{range:...}`, or where its value sits in the range. A range that `raw` keeps has `None`.
pub(in crate::build_state::items::craft) fn line_rolls(
    raw: &str,
    affix_line: &str,
) -> Vec<Option<f64>> {
    let parsed = parse_mod_line(raw);
    let values = parse_mod_pattern(&parsed.line).values;
    rolled_ranges(&parse_mod_pattern(affix_line))
        .map(|(index, (first, last))| {
            if let Some(range) = parsed.range {
                return Some(range.clamp(0.0, 1.0));
            }
            let value = (*values.get(index)?)?;
            Some(((value - first) / (last - first)).clamp(0.0, 1.0))
        })
        .collect()
}

/// The roll of item line `raw` of an affix whose line in the game data is `affix_line`: the first
/// one of [`line_rolls`]. `None` when the affix line has no range or the item line keeps it.
pub(in crate::build_state::items::craft) fn line_roll(raw: &str, affix_line: &str) -> Option<f64> {
    line_rolls(raw, affix_line).first().copied().flatten()
}

pub(super) fn line_matches(
    line: &ParsedPattern,
    candidate: &ParsedPattern,
    check_ranges: bool,
) -> bool {
    line.pattern == candidate.pattern
        && (!check_ranges || ranges_fit(&line.ranges, &candidate.ranges))
}

/// Parses an advanced-copy header such as `{ Prefix Modifier "Carapace" (Tier: 1) — Armour }`.
fn parse_advanced_header(group_id: usize, text: &str) -> Option<AdvancedHeader> {
    let inner = text.trim().strip_prefix("{ ")?.strip_suffix('}')?.trim();
    let mod_pos = inner.rfind("Modifier")?;
    let before = &inner[..mod_pos];
    let mut affix_type = None;
    let mut is_crafted = false;
    for word in before.split(|c: char| !c.is_ascii_alphabetic()) {
        if word.eq_ignore_ascii_case("prefix") {
            affix_type = Some(AffixType::Prefix);
        } else if word.eq_ignore_ascii_case("suffix") {
            affix_type = Some(AffixType::Suffix);
        } else if word.eq_ignore_ascii_case("crafted") {
            is_crafted = true;
        }
    }
    let affix_type = affix_type?;
    let after = &inner[mod_pos + "Modifier".len()..];
    let affix_name = after
        .split_once('"')
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(name, _)| name.to_owned())
        .filter(|name| !name.is_empty());
    Some(AdvancedHeader {
        group_id,
        affix_type,
        affix_name,
        is_crafted,
    })
}

fn group_lines_match(
    candidate: &CandidatePattern<'_>,
    lines: &[EligibleLine],
    check_ranges: bool,
) -> bool {
    if candidate.lines.len() != lines.len() {
        return false;
    }
    let mut matched = Vec::with_capacity(lines.len());
    for cand_line in &candidate.lines {
        let Some(index) = lines.iter().enumerate().position(|(idx, line)| {
            !matched.contains(&idx) && line_matches(&line.parsed, cand_line, check_ranges)
        }) else {
            return false;
        };
        matched.push(index);
    }
    true
}

fn find_advanced_group_match<'a>(
    patterns: &[CandidatePattern<'a>],
    header: &AdvancedHeader,
    lines: &[EligibleLine],
) -> Option<&'a ItemAffixDef> {
    let is_crafted = header.is_crafted || lines.iter().any(|line| line.is_crafted);
    let checks: [(bool, bool, bool); 5] = [
        (true, true, true),
        (false, true, true),
        (false, false, true),
        (true, false, false),
        (false, false, false),
    ];
    for (req_name, req_tag, check_ranges) in checks {
        if let Some(found) = patterns.iter().find(|candidate| {
            candidate.affix.affix_type == header.affix_type
                && (!req_name
                    || header
                        .affix_name
                        .as_deref()
                        .is_some_and(|name| candidate.affix.affix_name.eq_ignore_ascii_case(name)))
                && (!req_tag || (candidate.affix.source == AffixSource::Master) == is_crafted)
                && group_lines_match(candidate, lines, check_ranges)
        }) {
            return Some(found.affix);
        }
    }
    None
}

fn find_multiline_match(
    candidate: &CandidatePattern<'_>,
    eligible: &[EligibleLine],
    used: &[bool],
    require_tag_match: bool,
) -> Option<Vec<usize>> {
    let is_master = candidate.affix.source == AffixSource::Master;
    let mut matched = Vec::with_capacity(candidate.lines.len());
    for cand_line in &candidate.lines {
        let index = eligible.iter().enumerate().position(|(idx, line)| {
            !used[idx]
                && !matched.contains(&idx)
                && (!require_tag_match || line.is_crafted == is_master)
                && line_matches(&line.parsed, cand_line, true)
        })?;
        matched.push(index);
    }
    Some(matched)
}

fn record_affix<'a>(
    affix: &'a ItemAffixDef,
    lines: &[&EligibleLine],
    summary: &mut ExistingModSummary<'a>,
    seen_groups: &mut HashSet<String>,
) {
    let fractured = lines.iter().any(|line| line.is_fractured);
    let group_key = affix_group_key(affix).to_owned();
    if seen_groups.insert(group_key.clone()) {
        summary.active_groups.push(group_key);
        match affix.affix_type {
            AffixType::Prefix => summary.prefix_count += 1,
            AffixType::Suffix => summary.suffix_count += 1,
            _ => return,
        }
        summary.affixes.push(MatchedAffix {
            affix,
            fractured,
            lines: lines.iter().map(|line| line.position).collect(),
        });
    }
}

fn match_multiline_candidates<'a>(
    multiline: &[&CandidatePattern<'a>],
    eligible: &[EligibleLine],
    used: &mut [bool],
    require_tag_match: bool,
    summary: &mut ExistingModSummary<'a>,
    seen_groups: &mut HashSet<String>,
) {
    for candidate in multiline {
        let Some(indices) = find_multiline_match(candidate, eligible, used, require_tag_match)
        else {
            continue;
        };
        for &idx in &indices {
            used[idx] = true;
        }
        let lines: Vec<_> = indices.iter().map(|&idx| &eligible[idx]).collect();
        record_affix(candidate.affix, &lines, summary, seen_groups);
    }
}

fn find_single_line_match<'a>(
    singles: &[&CandidatePattern<'a>],
    line: &EligibleLine,
) -> Option<&'a ItemAffixDef> {
    let checks = [(true, true), (false, true), (true, false), (false, false)];
    for (require_tag, check_ranges) in checks {
        if let Some(candidate) = singles.iter().find(|candidate| {
            (!require_tag || (candidate.affix.source == AffixSource::Master) == line.is_crafted)
                && line_matches(&line.parsed, &candidate.lines[0], check_ranges)
        }) {
            return Some(candidate.affix);
        }
    }
    None
}

type AdvancedGroups = BTreeMap<usize, (AdvancedHeader, Vec<EligibleLine>)>;

fn partition_eligible_mods(
    mods: &[(TaggedModLine, Option<(usize, String)>)],
) -> (AdvancedGroups, Vec<EligibleLine>) {
    let mut advanced_groups: AdvancedGroups = BTreeMap::new();
    let mut plain_lines = Vec::new();
    for (position, (line, raw_header)) in mods.iter().enumerate() {
        if !matches!(line.tag.as_str(), "explicit" | "crafted" | "fractured") {
            continue;
        }
        let eligible = EligibleLine {
            position,
            is_crafted: line.tag == "crafted",
            is_fractured: line.tag == "fractured",
            parsed: parse_mod_pattern(&line.text),
        };
        if let Some((group_id, header_text)) = raw_header
            && let Some(header) = parse_advanced_header(*group_id, header_text)
        {
            let entry = advanced_groups
                .entry(header.group_id)
                .or_insert_with(|| (header, Vec::new()));
            entry.1.push(eligible);
        } else {
            plain_lines.push(eligible);
        }
    }
    (advanced_groups, plain_lines)
}

fn match_advanced_groups<'a>(
    advanced_groups: AdvancedGroups,
    patterns: &[CandidatePattern<'a>],
    summary: &mut ExistingModSummary<'a>,
    seen_groups: &mut HashSet<String>,
) {
    for (_, (header, group_lines)) in advanced_groups {
        if let Some(affix) = find_advanced_group_match(patterns, &header, &group_lines) {
            let lines: Vec<_> = group_lines.iter().collect();
            record_affix(affix, &lines, summary, seen_groups);
        } else {
            match header.affix_type {
                AffixType::Prefix => summary.prefix_count += 1,
                AffixType::Suffix => summary.suffix_count += 1,
                _ => {}
            }
        }
    }
}

/// Counts existing prefixes, suffixes, and active modifier groups on the item.
///
/// Respects advanced-copy `{ Prefix Modifier ... }` / `{ Suffix Modifier ... }` group boundaries
/// when present. For plain-text lines, multi-line hybrids are matched first only when all lines
/// match both pattern and numeric bounds, preventing separate high-roll affixes from being merged
/// into a lower-capped hybrid tier.
pub(in crate::build_state::items::craft) fn analyze_existing_mods<'a>(
    mods: &[(TaggedModLine, Option<(usize, String)>)],
    candidates: &[&'a ItemAffixDef],
) -> ExistingModSummary<'a> {
    let (advanced_groups, plain_lines) = partition_eligible_mods(mods);
    let patterns: Vec<CandidatePattern<'_>> = candidates
        .iter()
        .map(|&affix| CandidatePattern {
            affix,
            lines: affix
                .lines
                .iter()
                .map(|line| parse_mod_pattern(line))
                .collect(),
        })
        .collect();

    let mut seen_groups = HashSet::new();
    let mut summary = ExistingModSummary {
        prefix_count: 0,
        suffix_count: 0,
        active_groups: Vec::new(),
        affixes: Vec::new(),
    };
    match_advanced_groups(advanced_groups, &patterns, &mut summary, &mut seen_groups);

    let mut multiline: Vec<&CandidatePattern<'_>> = patterns
        .iter()
        .filter(|candidate| candidate.lines.len() > 1)
        .collect();
    multiline.sort_by_key(|a| std::cmp::Reverse(a.lines.len()));
    let singles: Vec<&CandidatePattern<'_>> = patterns
        .iter()
        .filter(|candidate| candidate.lines.len() == 1)
        .collect();

    let mut used = vec![false; plain_lines.len()];
    for require_tag in [true, false] {
        match_multiline_candidates(
            &multiline,
            &plain_lines,
            &mut used,
            require_tag,
            &mut summary,
            &mut seen_groups,
        );
    }

    for (idx, line) in plain_lines.iter().enumerate() {
        if !used[idx]
            && let Some(affix) = find_single_line_match(&singles, line)
        {
            used[idx] = true;
            record_affix(affix, &[line], &mut summary, &mut seen_groups);
        }
    }
    summary
        .affixes
        .sort_by_key(|matched| matched.lines.iter().min().copied());
    summary
}
