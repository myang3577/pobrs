//! `PoE` 1 modifier line matching, inverse-mod swapping, tokenizing, and `PearlOfTsoatha`
//! generation.

use std::collections::{BTreeMap, HashMap};

use super::super::api::TradeSiteStat;
use super::super::{
    QueryModEntry, find_number_token, matches_expires_rate, replace_word_before, strip_mod_text,
};
use crate::stat_descriptions::{StatDescriptions, StatValue};

const PEARL_STAT_HASH: &str = "4089743927";
const PEARL_SUPPORTS_KEY: &str = "display_indexable_non_active_support";

/// Pre-indexed stripped-text lookup for a trade stats category (`explicit`, `implicit`, `enchant`).
pub(super) struct StatLookup<'a> {
    by_stripped: HashMap<String, &'a TradeSiteStat>,
}

impl<'a> StatLookup<'a> {
    pub(super) fn build(entries: &'a [TradeSiteStat]) -> Self {
        let mut by_stripped = HashMap::with_capacity(entries.len());
        for entry in entries {
            by_stripped
                .entry(strip_mod_text(&entry.text))
                .or_insert(entry);
        }
        Self { by_stripped }
    }

    pub(super) fn find(&self, stripped: &str) -> Option<&'a TradeSiteStat> {
        self.by_stripped.get(stripped).copied()
    }
}

/// Matched trade stat plus any inverse/local override discovered during matching.
pub(super) struct MatchedStat<'a> {
    pub(super) stat: &'a TradeSiteStat,
    pub(super) inverse: bool,
    pub(super) inverse_key: Option<&'static str>,
    pub(super) local_override: Option<String>,
}

/// Matches `mod_line` against `lookup`, trying `(Local)` for local groups and `swap_inverse` on
/// failure. Updates `mod_line` in place when inverted.
pub(super) fn match_trade_stat<'a>(
    lookup: &StatLookup<'a>,
    group: &str,
    mod_line: &mut String,
) -> Option<MatchedStat<'a>> {
    let mut inverse = false;
    let mut inverse_key = None;
    loop {
        if group.contains("Local") {
            let local_key = strip_mod_text(&format!("{mod_line} (Local)"));
            if let Some(stat) = lookup.find(&local_key) {
                let local_override = stat
                    .text
                    .len()
                    .checked_sub(8)
                    .map(|n| stat.text[..n].to_owned());
                return Some(MatchedStat {
                    stat,
                    inverse,
                    inverse_key,
                    local_override,
                });
            }
        }
        if let Some(stat) = lookup.find(&strip_mod_text(mod_line)) {
            return Some(MatchedStat {
                stat,
                inverse,
                inverse_key,
                local_override: None,
            });
        }
        if inverse {
            return None;
        }
        let (swapped, key) = swap_inverse(mod_line);
        *mod_line = swapped;
        inverse = true;
        inverse_key = Some(key?);
    }
}

pub(super) fn resolve_mod_type<'a>(kind: Option<&'a str>, mod_id: Option<&str>) -> &'a str {
    let resolved = match kind {
        Some("Prefix" | "Suffix") => {
            if mod_id.is_some_and(|id| id.contains("AfflictionNotable")) {
                "PassiveNode"
            } else {
                "Explicit"
            }
        }
        Some(other) => other,
        None => "",
    };
    if resolved == "ScourgeUpside" {
        "Scourge"
    } else {
        resolved
    }
}

pub(super) fn format_stat_order(order: f64) -> String {
    if order.fract() == 0.0 {
        format!("{order:.0}")
    } else {
        format!("{order}")
    }
}

pub(super) fn apply_special_cases(
    raw_line: &str,
    group: &str,
) -> (String, Option<String>, Option<String>) {
    if (group.contains("Local") || group.contains("Shield"))
        && raw_line.ends_with("% Chance to Block")
    {
        return (
            format!("{raw_line} (Shields)"),
            Some("+#% Chance to Block".to_owned()),
            None,
        );
    }
    match raw_line {
        "You can apply an additional Curse" => (
            "You can apply 1 additional Curses".to_owned(),
            None,
            Some(raw_line.to_owned()),
        ),
        "Bow Attacks fire an additional Arrow" => (
            "Bow Attacks fire 1 additional Arrows".to_owned(),
            None,
            Some(raw_line.to_owned()),
        ),
        "Projectiles Pierce an additional Target" => (
            "Projectiles Pierce 1 additional Targets".to_owned(),
            None,
            Some(raw_line.to_owned()),
        ),
        "Has 1 Abyssal Socket" => (
            "Has 1 Abyssal Sockets".to_owned(),
            None,
            Some(raw_line.to_owned()),
        ),
        "Flasks gain a Charge every 3 seconds" => (
            "Flasks gain 1 Charges every 3 seconds".to_owned(),
            None,
            Some(raw_line.to_owned()),
        ),
        _ if is_utility_flask_charges_line(raw_line) => (
            raw_line.replace("Charges", "Charge"),
            Some("Utility Flasks gain # Charges every 3 seconds".to_owned()),
            None,
        ),
        _ => (raw_line.to_owned(), None, None),
    }
}

fn is_utility_flask_charges_line(line: &str) -> bool {
    line.strip_prefix("Utility Flasks gain ")
        .and_then(|rest| rest.strip_suffix(" Charges every 3 seconds"))
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// Port of `TradeHelpers.swapInverse` (`PoE` 1).
pub(in crate::extract::data_files::trade) fn swap_inverse(
    mod_line: &str,
) -> (String, Option<&'static str>) {
    let (swapped, key) = if mod_line.contains("increased") {
        (
            replace_word_before(mod_line, "increased", "-", "reduced"),
            "increased",
        )
    } else if mod_line.contains("reduced") {
        (
            replace_word_before(mod_line, "reduced", "-", "increased"),
            "reduced",
        )
    } else if mod_line.contains("more") {
        (replace_word_before(mod_line, "more", "-", "less"), "more")
    } else if mod_line.contains("less") {
        (replace_word_before(mod_line, "less", "-", "more"), "less")
    } else if matches_expires_rate(mod_line, "slower") {
        (
            replace_word_before(mod_line, "slower", "-", "faster"),
            "slower",
        )
    } else if matches_expires_rate(mod_line, "faster") {
        (
            replace_word_before(mod_line, "faster", "-", "slower"),
            "faster",
        )
    } else {
        return (mod_line.to_owned(), None);
    };
    if swapped == mod_line {
        (swapped, None)
    } else {
        (swapped, Some(key))
    }
}

/// Tokenizes numeric placeholders in `mod_line` guided by `#` positions in `trade_text`.
pub(super) fn tokenize(
    trade_text: &str,
    mod_line: &str,
    inverse: bool,
) -> Option<(Vec<f64>, Option<String>)> {
    let mut tokens = Vec::new();
    let mut search_from = 0usize;
    let mut tokenize_offset = 0usize;
    let mut last_sign: Option<String> = None;
    while let Some(rel) = trade_text[search_from..].find('#') {
        let pound_pos = search_from + rel;
        search_from = pound_pos + 1;
        let tok = find_number_token(mod_line, pound_pos + tokenize_offset)?;
        tokenize_offset += tok.end - tok.start - 1;
        let (min, max) = if inverse {
            let a = -tok.min;
            let b = -tok.max;
            if a > b { (b, a) } else { (a, b) }
        } else {
            last_sign = Some(tok.sign);
            (tok.min, tok.max)
        };
        tokens.push(min);
        tokens.push(max);
    }
    Some((tokens, last_sign))
}

/// Builds the `PearlOfTsoatha` query-mod group (4 slots x all support gems in `PearlSupports`).
pub(super) fn build_pearl_mods(
    stat_descriptions: &StatDescriptions,
) -> Result<BTreeMap<String, QueryModEntry>, String> {
    let supports = stat_descriptions
        .value_names
        .get(PEARL_SUPPORTS_KEY)
        .ok_or_else(|| format!("missing '{PEARL_SUPPORTS_KEY}' in stat_descriptions"))?;
    let mut entries = BTreeMap::new();
    for slot in 1..=4_u32 {
        for support in 1..=supports.len() {
            let support_num =
                u32::try_from(support).map_err(|err| format!("support index {support}: {err}"))?;
            let stats = BTreeMap::from([
                ("local_pearl_random_support_gem_2_level".to_owned(), 20.0),
                (
                    "local_pearl_random_support_gem_2_slot_index".to_owned(),
                    f64::from(slot),
                ),
                (
                    "local_pearl_random_support_gem_2_index".to_owned(),
                    f64::from(support_num),
                ),
            ]);
            let lines = stat_descriptions.describe(
                &stats,
                "stat_descriptions",
                crate::stat_descriptions::DescribeOptions::default(),
                |name, value| {
                    apply_pearl_transform(&stat_descriptions.value_names, name, value);
                },
            );
            let text = lines
                .into_iter()
                .map(|line| line.text)
                .collect::<Vec<_>>()
                .join(" ");
            let mut entry = QueryModEntry::from_stat(&TradeSiteStat {
                id: format!("explicit.stat_{PEARL_STAT_HASH}|{slot}|{support}"),
                text,
            });
            entry.ranges.insert("Ring".to_owned(), [1.0, 1.0]);
            entries.insert(format!("{slot}_{support:03}"), entry);
        }
    }
    Ok(entries)
}

fn apply_pearl_transform(
    value_names: &BTreeMap<String, Vec<String>>,
    name: &str,
    value: &mut StatValue,
) {
    if let (Some(list), Some(number)) = (value_names.get(name), value.number())
        && number.fract() == 0.0
        && number >= 1.0
    {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "1-based integer index into value_names"
        )]
        let index = number as usize - 1;
        let text = list.get(index).cloned().unwrap_or_default();
        *value = StatValue::Text(text);
    }
}
