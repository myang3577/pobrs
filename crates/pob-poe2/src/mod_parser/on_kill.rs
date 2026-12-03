//! `recover # of maximum <resource> on kill` lines (`ModParser.lua:5076-5099`).

use pob_core::mod_db::{Mod, ModTag, ModType, PercentStatTag};

use super::ParseResult;

/// Resource names of the lines and their stat names.
const RESOURCES: &[(&str, &str)] = &[
    ("life", "Life"),
    ("mana", "Mana"),
    ("energy shield", "EnergyShield"),
];

/// Parses `recover #% of [maximum] <resource> on kill` and `lose #% of [maximum] <resource> on
/// kill` into a percent of the resource per kill. Upstream allows `maximum` only for the Life lines
/// and for "recover ... mana"; other forms fall through to the generic parser.
pub(super) fn parse_percent_on_kill(lower: &str) -> Option<ParseResult> {
    let (sign, rest) = if let Some(rest) = lower.strip_prefix("recover ") {
        (1.0, rest)
    } else {
        (-1.0, lower.strip_prefix("lose ")?)
    };
    let (num, rest) = rest.split_once("% of ")?;
    let (has_maximum, rest) = match rest.strip_prefix("maximum ") {
        Some(rest) => (true, rest),
        None => (false, rest),
    };
    let resource = rest.strip_suffix(" on kill")?;
    let (_, stat) = RESOURCES.iter().find(|(name, _)| *name == resource)?;
    if has_maximum && !(*stat == "Life" || (sign > 0.0 && *stat == "Mana")) {
        return None;
    }
    // Upstream captures `%d+` only.
    if num.is_empty() || !num.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let percent = num.parse::<f64>().ok()?;
    let tag = ModTag::PercentStat(PercentStatTag {
        stat: (*stat).to_owned(),
        percent: Some(percent),
        ..PercentStatTag::default()
    });
    Some(ParseResult {
        mods: vec![Mod::number(&format!("{stat}OnKill"), ModType::Base, sign).with_tag(tag)],
        unparsed_remainder: None,
    })
}
