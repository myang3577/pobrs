//! Armour, ailment threshold, and resistance defence wordings (`ModParser.lua:2667-2683`).

use std::collections::BTreeMap;

use pob_core::mod_db::{Mod, ModTag, ModType, ModValue, PercentStatTag};

use super::ParseResult;
use super::special::damage_type_name;

/// Source names of `gain #% of <source> as extra <target>` lines.
const SOURCES: &[(&str, &str)] = &[
    ("armour", "Armour"),
    ("evasion rating", "Evasion"),
    ("energy shield", "EnergyShield"),
    ("maximum energy shield", "EnergyShield"),
    ("maximum life", "Life"),
    ("maximum mana", "Mana"),
];

/// Target suffixes of the same lines (`ModParser.lua:6424-6429`).
const TARGETS: &[(&str, &str)] = &[
    ("as extra armour", "Armour"),
    ("as armour", "Armour"),
    ("as extra maximum energy shield", "EnergyShield"),
    ("added as energy shield", "EnergyShield"),
    ("as extra maximum runic ward", "Ward"),
];

/// Parses `defend with #% of armour [while not on low energy shield | while you have energy
/// shield | during effect]` into an `ArmourDefense` maximum. The mod holds the part above 100%.
pub(super) fn parse_defend_with_armour(lower: &str) -> Option<ParseResult> {
    let rest = lower.strip_prefix("defend with ")?;
    let (percent, condition) = rest.split_once("% of armour")?;
    let value = percent.parse::<f64>().ok()?.max(0.0) - 100.0;
    let mut armour_defense = Mod::number("ArmourDefense", ModType::Max, value);
    match condition.trim() {
        "" | "during effect" => {}
        "while not on low energy shield" => {
            armour_defense = armour_defense
                .with_source("Armour and Energy Shield Mastery")
                .with_tag(ModTag::not_condition("LowEnergyShield"));
        }
        "while you have energy shield" => {
            armour_defense = armour_defense.with_tag(ModTag::condition("HaveEnergyShield"));
        }
        _ => return None,
    }
    Some(ParseResult {
        mods: vec![armour_defense],
        unparsed_remainder: None,
    })
}

/// Parses `gain #% of <defence> as extra <defence>` (`ModParser.lua:6424-6429`). Damage types
/// are read elsewhere.
pub(super) fn parse_defence_gain_as(lower: &str) -> Option<ParseResult> {
    let (percent, rest) = lower.strip_prefix("gain ")?.split_once("% of ")?;
    let (source, target) = TARGETS.iter().find_map(|(suffix, target)| {
        let source = rest.strip_suffix(suffix)?.trim_end();
        let source = SOURCES.iter().find(|(n, _)| *n == source)?.1;
        Some((source, *target))
    })?;
    let value = percent.parse::<f64>().ok()?;
    Some(ParseResult {
        mods: vec![Mod::number(
            &format!("{source}GainAs{target}"),
            ModType::Base,
            value,
        )],
        unparsed_remainder: None,
    })
}

/// Parses `break #% increased armour` and `#% increased effect of fully broken armour`.
pub(super) fn parse_armour_break(lower: &str) -> Option<ParseResult> {
    let (name, num) = if let Some(num) = lower
        .strip_prefix("break ")
        .and_then(|rest| rest.strip_suffix("% increased armour"))
    {
        ("ArmourBreakPerHit", num)
    } else {
        let num = lower.strip_suffix("% increased effect of fully broken armour")?;
        ("FullyBrokenArmourEffect", num)
    };
    Some(ParseResult {
        mods: vec![Mod::number(name, ModType::Inc, num.parse().ok()?)],
        unparsed_remainder: None,
    })
}

/// Parses `gain #% of evasion rating as extra ailment threshold`, which adds a share of the stat.
pub(super) fn parse_extra_ailment_threshold(lower: &str) -> Option<ParseResult> {
    let percent = lower
        .strip_prefix("gain ")?
        .strip_suffix("% of evasion rating as extra ailment threshold")?;
    let tag = ModTag::PercentStat(PercentStatTag {
        stat: "Evasion".to_owned(),
        percent: Some(percent.parse().ok()?),
        ..PercentStatTag::default()
    });
    Some(ParseResult {
        mods: vec![Mod::number("AilmentThreshold", ModType::Base, 1.0).with_tag(tag)],
        unparsed_remainder: None,
    })
}

/// Parses the wordings that set `IgnoreNonNegativeEleRes` (`ModParser.lua:3433`, `6187`).
pub(super) fn parse_ignore_non_negative_resistance(lower: &str) -> Option<ParseResult> {
    let tag = match lower {
        "critical hits ignore non-negative enemy monster elemental resistances" => {
            ModTag::condition("CriticalStrike")
        }
        "hits ignore non-negative elemental resistances of frozen enemies" => {
            ModTag::ActorCondition {
                actor: Some("enemy".to_owned()),
                var: Some("Frozen".to_owned()),
                neg: false,
            }
        }
        _ => return None,
    };
    Some(ParseResult {
        mods: vec![Mod::flag("IgnoreNonNegativeEleRes").with_tag(tag)],
        unparsed_remainder: None,
    })
}

/// Reads `[item] <defence> on equipped <slot>` after a `per #` and returns the stat of the slot
/// (`ArmourOnGloves`) and the rest of the line (`ModParser.lua:1627-1638`).
pub(super) fn per_equipped_item(after: &str) -> Option<(String, &str)> {
    let after = after.strip_prefix("item ").unwrap_or(after);
    let (kind, rest) = [
        ("armour", "Armour"),
        ("evasion rating", "Evasion"),
        ("evasion", "Evasion"),
        ("energy shield", "EnergyShield"),
    ]
    .into_iter()
    .find_map(|(text, kind)| Some((kind, after.strip_prefix(text)?)))?;
    let rest = rest.strip_prefix(" on equipped ")?;
    let (slot, tail) = [
        ("helmet", "Helmet"),
        ("gloves", "Gloves"),
        ("boots", "Boots"),
        ("body armour", "Body Armour"),
        ("armour items", "AllArmourItems"),
    ]
    .into_iter()
    .find_map(|(text, slot)| Some((slot, rest.strip_prefix(text)?)))?;
    Some((format!("{kind}On{slot}"), tail))
}

/// Reads `[item] <defence> on [equipped] shield` after a `per #` and returns the stats of the
/// shield slot (`ArmourOnWeapon 2`) and the rest of the line (`ModParser.lua:1638-1641`).
pub(super) fn per_shield_item(after: &str) -> Option<(Vec<String>, &str)> {
    let after = after.strip_prefix("item ").unwrap_or(after);
    let (kinds, rest) = [
        ("armour and evasion", &["Armour", "Evasion"][..]),
        ("armour or evasion", &["Armour", "Evasion"]),
        ("armour", &["Armour"]),
        ("evasion", &["Evasion"]),
        ("energy shield", &["EnergyShield"]),
    ]
    .into_iter()
    .find_map(|(text, kinds)| Some((kinds, after.strip_prefix(text)?)))?;
    let rest = rest.strip_prefix(" rating").unwrap_or(rest);
    let rest = rest.strip_prefix(" on ")?;
    let rest = rest.strip_prefix("equipped ").unwrap_or(rest);
    let tail = rest.strip_prefix("shield")?;
    let stats = kinds
        .iter()
        .map(|kind| format!("{kind}OnWeapon 2"))
        .collect();
    Some((stats, tail))
}

/// Parses `require # fewer enemies to be surrounded` (`ModParser.lua:4694`).
pub(super) fn parse_surrounded_minimum(lower: &str) -> Option<ParseResult> {
    let count = lower
        .strip_prefix("require ")?
        .strip_suffix(" fewer enemies to be surrounded")?;
    Some(ParseResult {
        mods: vec![Mod::number(
            "SurroundedMinimum",
            ModType::Base,
            -count.parse::<f64>().ok()?,
        )],
        unparsed_remainder: None,
    })
}

/// Parses combined ailment immunity lines (`ModParser.lua`).
fn parse_ailment_immunity(lower: &str) -> Option<ParseResult> {
    (lower == "you cannot be chilled or frozen").then(|| ParseResult {
        mods: vec![Mod::flag("ChillImmune"), Mod::flag("FreezeImmune")],
        unparsed_remainder: None,
    })
}

/// Parses `leech life #% faster|slower` (`ModParser.lua:2418-2419`).
fn parse_leech_life_speed(lower: &str) -> Option<ParseResult> {
    let rest = lower.strip_prefix("leech life ")?;
    let (num, sign) = rest
        .strip_suffix("% faster")
        .map(|num| (num, 1.0))
        .or_else(|| rest.strip_suffix("% slower").map(|num| (num, -1.0)))?;
    Some(ParseResult {
        mods: vec![Mod::number(
            "LifeLeechRate",
            ModType::Inc,
            sign * num.parse::<f64>().ok()?,
        )],
        unparsed_remainder: None,
    })
}

pub(super) fn parse_taken_as(lower: &str) -> Option<ParseResult> {
    let (num_str, rest) = lower.split_once("% of ")?;
    let amount: f64 = num_str.parse().ok()?;
    let (src_word, tail) = rest.split_once(" damage ")?;
    let src = damage_type_name(src_word)?;
    let (from_hits, after_taken) = if let Some(s) = tail.strip_prefix("from hits taken as ") {
        (true, s)
    } else {
        let s = tail.strip_prefix("taken as ")?;
        (false, s)
    };
    let kind = if from_hits {
        "DamageFromHitsTakenAs"
    } else {
        "DamageTakenAs"
    };
    if after_taken == "damage of a random element" {
        let share = amount / 3.0;
        let mods = ["Fire", "Cold", "Lightning"]
            .into_iter()
            .map(|dst| Mod::number(&format!("{src}{kind}{dst}"), ModType::Base, share))
            .collect();
        return Some(ParseResult {
            mods,
            unparsed_remainder: None,
        });
    }
    let dst_word = after_taken.strip_suffix(" damage").unwrap_or(after_taken);
    let dst = damage_type_name(dst_word)?;
    Some(ParseResult {
        mods: vec![Mod::number(
            &format!("{src}{kind}{dst}"),
            ModType::Base,
            amount,
        )],
        unparsed_remainder: None,
    })
}

/// Reads the Bloodbarrier modifier: the `ExtraSkill` grant, as upstream
/// (`ModParser.lua:3681-3686`), and the damage and duration of the granted skill. The calculation
/// reads the skill of a saved `Item:` socket group, so the grant does not add a second skill.
pub(super) fn parse_bloodbarrier(lower: &str) -> Option<ParseResult> {
    let text = lower.strip_prefix("inflict corrupted blood for ")?;
    let (duration, damage) = text.split_once(" seconds on block, dealing ")?;
    let percent = damage.strip_suffix("% of your maximum life as physical damage per second")?;
    let skill = ModTag::SkillId {
        skill_id: "BloodbarrierPlayer".to_owned(),
    };
    Some(ParseResult {
        mods: vec![
            Mod::new(
                "ExtraSkill",
                ModType::List,
                ModValue::ListEntry(BTreeMap::from([
                    (
                        "skillId".to_owned(),
                        ModValue::Text("BloodbarrierPlayer".to_owned()),
                    ),
                    ("level".to_owned(), ModValue::Number(1.0)),
                    ("noSupports".to_owned(), ModValue::Bool(true)),
                    ("name".to_owned(), ModValue::Text("Bloodbarrier".to_owned())),
                ])),
            ),
            Mod::number("PrimaryDuration", ModType::Base, duration.parse().ok()?)
                .with_tag(skill.clone()),
            Mod::number("PhysicalDot", ModType::Base, percent.parse().ok()?)
                .with_tag(skill)
                .with_tag(ModTag::PercentStat(PercentStatTag {
                    stat: "Life".to_owned(),
                    percent: Some(1.0),
                    ..PercentStatTag::default()
                })),
        ],
        unparsed_remainder: None,
    })
}

/// Dispatches all defence-specific line parsers.
pub(super) fn parse_defence_line(lower: &str) -> Option<ParseResult> {
    parse_defend_with_armour(lower)
        .or_else(|| parse_defence_gain_as(lower))
        .or_else(|| parse_armour_break(lower))
        .or_else(|| parse_extra_ailment_threshold(lower))
        .or_else(|| parse_ignore_non_negative_resistance(lower))
        .or_else(|| parse_ailment_immunity(lower))
        .or_else(|| parse_leech_life_speed(lower))
}
