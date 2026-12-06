//! Existing item modifier pattern normalization and affix slot occupancy analysis.

use std::collections::HashSet;

use pob_data_gen::game_data::{AffixSource, AffixType, ItemAffixDef};

use super::TaggedModLine;

/// Matched affix counts and active mutual-exclusion groups on an item.
pub(super) struct ExistingModSummary {
    /// Matched explicit, crafted, or fractured prefix count.
    pub(super) prefix_count: usize,
    /// Matched explicit, crafted, or fractured suffix count.
    pub(super) suffix_count: usize,
    /// Mutual-exclusion modifier group keys already present on the item.
    pub(super) active_groups: Vec<String>,
}

struct EligibleLine {
    is_crafted: bool,
    pattern: String,
}

struct CandidatePattern<'a> {
    affix: &'a ItemAffixDef,
    lines: Vec<String>,
}

/// Returns the mutual-exclusion group key for `affix`, falling back to its unique ID.
pub(super) fn affix_group_key(affix: &ItemAffixDef) -> &str {
    if affix.group.is_empty() {
        &affix.id
    } else {
        &affix.group
    }
}

/// Computes `(max_prefixes, max_suffixes)` for an item's rarity and item class.
pub(super) fn affix_slot_limits(rarity: &str, item_type: &str) -> (usize, usize) {
    match rarity {
        "MAGIC" => (1, 1),
        "RARE" => match item_type {
            "Jewel" | "Graft" => (2, 2),
            "Flask" | "Charm" | "Tincture" => (1, 1),
            _ => (3, 3),
        },
        _ => (0, 0),
    }
}

/// Normalizes a modifier line by replacing numbers and `(min-max)` roll ranges with `#`.
fn normalize_mod_pattern(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(ch) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix('(')
            && let Some((inside, tail)) = after.split_once(')')
            && is_numeric_range(inside)
        {
            out.push('#');
            rest = tail;
        } else if ch.is_ascii_digit() {
            out.push('#');
            rest = trim_leading_number(rest);
        } else {
            out.push(ch.to_ascii_lowercase());
            rest = &rest[ch.len_utf8()..];
        }
    }
    out
}

fn is_numeric_range(text: &str) -> bool {
    let search_from = usize::from(text.starts_with(['+', '-']));
    let Some(offset) = text[search_from..].find('-') else {
        return false;
    };
    let split = search_from + offset;
    text[..split].parse::<f64>().is_ok() && text[split + 1..].parse::<f64>().is_ok()
}

fn trim_leading_number(text: &str) -> &str {
    let mut rest = text.trim_start_matches(|c: char| c.is_ascii_digit());
    if let Some(after_dot) = rest.strip_prefix('.')
        && after_dot.starts_with(|c: char| c.is_ascii_digit())
    {
        rest = after_dot.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    rest
}

fn find_multiline_match(
    candidate: &CandidatePattern<'_>,
    eligible: &[EligibleLine],
    used: &[bool],
    require_tag_match: bool,
) -> Option<Vec<usize>> {
    let is_master = candidate.affix.source == AffixSource::Master;
    let mut matched = Vec::with_capacity(candidate.lines.len());
    for pattern in &candidate.lines {
        let index = eligible.iter().enumerate().position(|(idx, line)| {
            !used[idx]
                && !matched.contains(&idx)
                && (!require_tag_match || line.is_crafted == is_master)
                && line.pattern == *pattern
        })?;
        matched.push(index);
    }
    Some(matched)
}

fn record_affix(
    affix: &ItemAffixDef,
    summary: &mut ExistingModSummary,
    seen_groups: &mut HashSet<String>,
) {
    let group_key = affix_group_key(affix).to_owned();
    if seen_groups.insert(group_key.clone()) {
        summary.active_groups.push(group_key);
        match affix.affix_type {
            AffixType::Prefix => summary.prefix_count += 1,
            AffixType::Suffix => summary.suffix_count += 1,
            _ => {}
        }
    }
}

fn match_multiline_candidates(
    multiline: &[&CandidatePattern<'_>],
    eligible: &[EligibleLine],
    used: &mut [bool],
    require_tag_match: bool,
    summary: &mut ExistingModSummary,
    seen_groups: &mut HashSet<String>,
) {
    for candidate in multiline {
        let Some(indices) = find_multiline_match(candidate, eligible, used, require_tag_match)
        else {
            continue;
        };
        for idx in indices {
            used[idx] = true;
        }
        record_affix(candidate.affix, summary, seen_groups);
    }
}

fn find_single_line_match<'a>(
    singles: &[&CandidatePattern<'a>],
    line: &EligibleLine,
) -> Option<&'a ItemAffixDef> {
    singles
        .iter()
        .find(|candidate| {
            (candidate.affix.source == AffixSource::Master) == line.is_crafted
                && candidate.lines[0] == line.pattern
        })
        .or_else(|| {
            singles
                .iter()
                .find(|candidate| candidate.lines[0] == line.pattern)
        })
        .map(|candidate| candidate.affix)
}

/// Counts existing prefixes, suffixes, and active modifier groups on the item.
///
/// Multi-line hybrid candidates are matched first only when all of their lines are present on the
/// item, consuming those lines before single-line candidates are matched.
pub(super) fn analyze_existing_mods(
    mods: &[TaggedModLine],
    candidates: &[&ItemAffixDef],
) -> ExistingModSummary {
    let eligible: Vec<EligibleLine> = mods
        .iter()
        .filter(|line| matches!(line.tag.as_str(), "explicit" | "crafted" | "fractured"))
        .map(|line| EligibleLine {
            is_crafted: line.tag == "crafted",
            pattern: normalize_mod_pattern(&line.text),
        })
        .collect();
    let patterns: Vec<CandidatePattern<'_>> = candidates
        .iter()
        .map(|&affix| CandidatePattern {
            affix,
            lines: affix
                .lines
                .iter()
                .map(|line| normalize_mod_pattern(line))
                .collect(),
        })
        .collect();

    let mut multiline: Vec<&CandidatePattern<'_>> = patterns
        .iter()
        .filter(|candidate| candidate.lines.len() > 1)
        .collect();
    multiline.sort_by_key(|a| std::cmp::Reverse(a.lines.len()));
    let singles: Vec<&CandidatePattern<'_>> = patterns
        .iter()
        .filter(|candidate| candidate.lines.len() == 1)
        .collect();

    let mut used = vec![false; eligible.len()];
    let mut seen_groups = HashSet::new();
    let mut summary = ExistingModSummary {
        prefix_count: 0,
        suffix_count: 0,
        active_groups: Vec::new(),
    };

    match_multiline_candidates(
        &multiline,
        &eligible,
        &mut used,
        true,
        &mut summary,
        &mut seen_groups,
    );
    match_multiline_candidates(
        &multiline,
        &eligible,
        &mut used,
        false,
        &mut summary,
        &mut seen_groups,
    );

    for (idx, line) in eligible.iter().enumerate() {
        if used[idx] {
            continue;
        }
        if let Some(affix) = find_single_line_match(&singles, line) {
            used[idx] = true;
            record_affix(affix, &mut summary, &mut seen_groups);
        }
    }
    summary
}
