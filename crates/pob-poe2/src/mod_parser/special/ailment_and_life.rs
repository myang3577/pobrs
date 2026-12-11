//! Magnitude of elemental ailments (`ModParser.lua:3869`) and attack damage from maximum life
//! (`ModParser.lua:5855`).

use pob_core::mod_db::{KeywordFlags, Mod, ModTag, ModType, PercentStatTag};

use super::super::ParseResult;
use super::damage_type_name;
use super::extra::{number, parsed};
use crate::calc::skill_type_id;

/// Parses `#% increased magnitude of elemental ailments you inflict [with spells]`.
fn parse_elemental_ailment_magnitude(lower: &str) -> Option<ParseResult> {
    let (num, rest) = lower.split_once("% ")?;
    let (direction, rest) = rest.split_once(" magnitude of elemental ailments you inflict")?;
    let sign = match direction {
        "increased" => 1.0,
        "reduced" => -1.0,
        _ => return None,
    };
    let (ignite, spell) = match rest {
        "" => (KeywordFlags::IGNITE, KeywordFlags::NONE),
        " with spells" => (
            KeywordFlags::IGNITE | KeywordFlags::SPELL | KeywordFlags::MATCH_ALL,
            KeywordFlags::SPELL,
        ),
        _ => return None,
    };
    let value = sign * number(num)?;
    Some(parsed(
        [
            ("AilmentMagnitude", ignite),
            ("EnemyShockMagnitude", spell),
            ("EnemyChillMagnitude", spell),
        ]
        .into_iter()
        .map(|(name, keywords)| Mod::number(name, ModType::Inc, value).with_keyword_flags(keywords))
        .collect(),
    ))
}

/// Parses `attacks have added <type> damage equal to #% of maximum life`.
fn parse_attack_damage_from_life(lower: &str) -> Option<ParseResult> {
    let (kind, rest) = lower
        .strip_prefix("attacks have added ")?
        .split_once(" damage equal to ")?;
    let kind = damage_type_name(kind)?;
    let percent = Some(number(rest.strip_suffix("% of maximum life")?)?);
    Some(parsed(
        ["Min", "Max"]
            .into_iter()
            .map(|bound| {
                Mod::number(&format!("{kind}{bound}"), ModType::Base, 1.0)
                    .with_tag(ModTag::PercentStat(PercentStatTag {
                        stat: "Life".to_owned(),
                        percent,
                        ..PercentStatTag::default()
                    }))
                    .with_tag(ModTag::SkillType {
                        skill_type: skill_type_id("Attack"),
                        neg: false,
                    })
            })
            .collect(),
    ))
}

/// Parses the lines of this module. Returns `None` for other lines.
pub(super) fn parse_line(lower: &str) -> Option<ParseResult> {
    parse_elemental_ailment_magnitude(lower).or_else(|| parse_attack_damage_from_life(lower))
}
