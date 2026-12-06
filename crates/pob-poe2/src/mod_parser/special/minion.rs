//! Minion duration and revival wordings (`ModParser.lua:648`, `4749`).

use pob_core::mod_db::{Mod, ModTag, ModType};

use super::super::ParseResult;
use super::extra::{number, parsed};
use crate::calc::skill_type_id;

/// Parses `#% increased/reduced Minion Duration` (`ModParser.lua:648`).
fn parse_minion_duration(lower: &str) -> Option<ParseResult> {
    let (value, sign) = if let Some(v) = lower.strip_suffix(" increased minion duration") {
        (v, 1.0)
    } else {
        (lower.strip_suffix(" reduced minion duration")?, -1.0)
    };
    let amount = number(value)? * sign;
    Some(parsed(vec![
        Mod::number("Duration", ModType::Inc, amount).with_tag(ModTag::SkillType {
            skill_type: skill_type_id("CreatesMinion"),
            neg: false,
        }),
    ]))
}

/// Parses `minions revive #% faster` (`ModParser.lua:4749`).
fn parse_minion_revival(lower: &str) -> Option<ParseResult> {
    let num = lower
        .strip_prefix("minions revive ")?
        .strip_suffix("% faster")?;
    Some(parsed(vec![Mod::number(
        "MinionRevivalSpeed",
        ModType::Inc,
        number(num)?,
    )]))
}

/// Parses the minion duration and revival lines. Returns `None` for other lines.
pub(super) fn parse_minion_line(lower: &str) -> Option<ParseResult> {
    parse_minion_duration(lower).or_else(|| parse_minion_revival(lower))
}
