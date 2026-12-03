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
/// kill` into a percent of the resource per kill.
pub(super) fn parse_percent_on_kill(lower: &str) -> Option<ParseResult> {
    let (sign, rest) = if let Some(rest) = lower.strip_prefix("recover ") {
        (1.0, rest)
    } else {
        (-1.0, lower.strip_prefix("lose ")?)
    };
    let (num, rest) = rest.split_once("% of ")?;
    let rest = rest.strip_prefix("maximum ").unwrap_or(rest);
    let resource = rest.strip_suffix(" on kill")?;
    let (_, stat) = RESOURCES.iter().find(|(name, _)| *name == resource)?;
    let percent = num.parse::<f64>().ok().filter(|n| n.is_finite())?;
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
