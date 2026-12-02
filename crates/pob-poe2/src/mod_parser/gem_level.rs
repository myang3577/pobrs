//! Parser for `+/-N to Level of all [<group>] Skills` modifier lines.

use pob_core::mod_db::{KeywordFlags, Mod, ModTag, ModType, SkillNameTag};

use super::ParseResult;
use crate::calc::skill_type_id;

/// Keyword of a skill group word in a gem level line.
fn level_keyword(word: &str) -> Option<KeywordFlags> {
    Some(match word {
        "spell" => KeywordFlags::SPELL,
        "attack" => KeywordFlags::ATTACK,
        "minion" => KeywordFlags::MINION,
        "physical" => KeywordFlags::PHYSICAL,
        "fire" => KeywordFlags::FIRE,
        "cold" => KeywordFlags::COLD,
        "lightning" => KeywordFlags::LIGHTNING,
        "chaos" => KeywordFlags::CHAOS,
        _ => return None,
    })
}

/// Skill type name of a gem level group word.
fn level_skill_type(word: &str) -> Option<&'static str> {
    Some(match word {
        "projectile" => "Projectile",
        "melee" => "Melee",
        "area" => "Area",
        _ => return None,
    })
}

/// Applies keyword flags, `SkillType` tags, or a `SkillName` tag to a `GemLevel` modifier.
fn apply_gem_level_group(gem_level: &mut Mod, group: &str) {
    let mut kw_flags = KeywordFlags::NONE;
    let mut kw_count = 0usize;
    let mut skill_types = Vec::new();
    for word in group.split_whitespace() {
        if let Some(kw) = level_keyword(word) {
            kw_flags |= kw;
            kw_count += 1;
        } else if let Some(st) = level_skill_type(word) {
            skill_types.push(st);
        } else {
            gem_level.tags.push(ModTag::SkillName(SkillNameTag {
                skill_names: vec![group.to_owned()],
                ..SkillNameTag::default()
            }));
            return;
        }
    }
    if kw_count == 1 {
        gem_level.keyword_flags = kw_flags;
    } else if kw_count > 1 {
        gem_level.tags.push(ModTag::KeywordFlagAnd {
            keyword_flags: kw_flags,
        });
    }
    for st in skill_types {
        gem_level.tags.push(ModTag::SkillType {
            skill_type: skill_type_id(st),
            neg: false,
        });
    }
}

/// Parses `+/-N to Level of all [<group>] Skills` into a `GemLevel` mod.
pub(super) fn parse_gem_level_line(lower: &str) -> Option<ParseResult> {
    let sign = if lower.starts_with('-') { -1.0 } else { 1.0 };
    let rest = lower
        .strip_prefix('+')
        .or_else(|| lower.strip_prefix('-'))?;
    let (number, rest) = rest.split_once(" to level of all ")?;
    let group = if matches!(rest, "skills" | "skill") {
        ""
    } else {
        rest.strip_suffix(" skills")
            .or_else(|| rest.strip_suffix(" skill"))?
    };
    let number: f64 = number.parse::<f64>().ok().filter(|n| n.is_finite())? * sign;
    let mut gem_level = Mod::number("GemLevel", ModType::Base, number);
    apply_gem_level_group(&mut gem_level, group);
    Some(ParseResult {
        mods: vec![gem_level],
        unparsed_remainder: None,
    })
}
