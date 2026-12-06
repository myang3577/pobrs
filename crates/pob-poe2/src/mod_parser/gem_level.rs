//! Parser for `+/-N to Level of all [<group>] Skills` modifier lines.

use pob_core::mod_db::{EvalConfig, KeywordFlags, Mod, ModTag, ModType, SkillNameTag};
use pob_data_gen::game_data::GemDef;

use super::ParseResult;
use crate::calc::skill_type_id;

/// Pseudo skill type of a gem that requires an attribute, for `with a <Attribute> requirement`.
fn requirement_type(attribute: &str) -> Option<&'static str> {
    Some(match attribute {
        "strength" => "GemRequiresStrength",
        "dexterity" => "GemRequiresDexterity",
        "intelligence" => "GemRequiresIntelligence",
        _ => return None,
    })
}

/// Adds what a gem level line can match on the gem itself (`calcLib.gemIsType`,
/// `CalcTools.lua:136`): the keyword of each gem tag, such as the `spell` tag of Spell Totem, and
/// the skill type of each `melee`, `projectile`, and `area` gem tag, and the pseudo skill types of
/// the attributes the gem requires. Upstream matches a requirement when its weight is above 1.
pub(crate) fn with_gem_types(mut cfg: EvalConfig, gem: Option<&GemDef>) -> EvalConfig {
    let Some(gem) = gem else {
        return cfg;
    };
    for keyword in gem.tags.iter().filter_map(|tag| level_keyword(tag)) {
        cfg.keyword_flags |= keyword;
    }
    for name in gem.tags.iter().filter_map(|tag| level_skill_type(tag)) {
        cfg.skill_types.insert(skill_type_id(name));
    }
    let weights = [
        (gem.req_str, "strength"),
        (gem.req_dex, "dexterity"),
        (gem.req_int, "intelligence"),
    ];
    for (weight, attribute) in weights {
        if let Some(name) = requirement_type(attribute).filter(|_| weight > 1) {
            cfg.skill_types.insert(skill_type_id(name));
        }
    }
    cfg
}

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

/// Splits a trailing `with a[n] <Attribute> requirement` from the group text.
fn split_requirement(rest: &str) -> (&str, Option<&'static str>) {
    let Some(body) = rest.strip_suffix(" requirement") else {
        return (rest, None);
    };
    let Some((head, attribute)) = body.rsplit_once(' ') else {
        return (rest, None);
    };
    let head = head
        .strip_suffix(" with an")
        .or_else(|| head.strip_suffix(" with a"));
    match (head, requirement_type(attribute)) {
        (Some(head), Some(name)) => (head, Some(name)),
        _ => (rest, None),
    }
}

/// Parses `+/-N to Level of all [<group>] Skills` into a `GemLevel` mod.
pub(super) fn parse_gem_level_line(lower: &str) -> Option<ParseResult> {
    let sign = if lower.starts_with('-') { -1.0 } else { 1.0 };
    let rest = lower
        .strip_prefix('+')
        .or_else(|| lower.strip_prefix('-'))?;
    let (number, rest) = rest.split_once(" to level of all ")?;
    let (rest, requirement) = split_requirement(rest);
    let group = if matches!(rest, "skills" | "skill") {
        ""
    } else {
        rest.strip_suffix(" skills")
            .or_else(|| rest.strip_suffix(" skill"))?
    };
    let number: f64 = number.parse::<f64>().ok().filter(|n| n.is_finite())? * sign;
    let mut gem_level = Mod::number("GemLevel", ModType::Base, number);
    apply_gem_level_group(&mut gem_level, group);
    if let Some(name) = requirement {
        gem_level.tags.push(ModTag::SkillType {
            skill_type: skill_type_id(name),
            neg: false,
        });
    }
    Some(ParseResult {
        mods: vec![gem_level],
        unparsed_remainder: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gem(req_str: u32, req_dex: u32, req_int: u32) -> Result<GemDef, String> {
        gem_with_tags(req_str, req_dex, req_int, &[])
    }

    fn gem_with_tags(
        req_str: u32,
        req_dex: u32,
        req_int: u32,
        tags: &[&str],
    ) -> Result<GemDef, String> {
        serde_json::from_value(serde_json::json!({
            "additional_granted_effect_ids": [], "granted_effect_id": "G", "id": "G",
            "is_support": false, "name": "G", "natural_max_level": 20,
            "req_str": req_str, "req_dex": req_dex, "req_int": req_int,
            "secondary_granted_effect_id": null, "tags": tags
        }))
        .map_err(|e| e.to_string())
    }

    #[test]
    fn requirement_types_need_a_weight_above_one() -> Result<(), String> {
        let types = |def: &GemDef| with_gem_types(EvalConfig::default(), Some(def)).skill_types;
        let dex = skill_type_id("GemRequiresDexterity");
        let int = skill_type_id("GemRequiresIntelligence");
        let mixed = types(&gem(0, 100, 1)?);
        assert!(mixed.contains(&dex));
        assert!(!mixed.contains(&int));
        assert!(types(&gem(0, 0, 0)?).is_empty());
        assert!(
            with_gem_types(EvalConfig::default(), None)
                .skill_types
                .is_empty()
        );
        Ok(())
    }

    #[test]
    fn gem_tags_add_the_skill_types_of_level_groups() -> Result<(), String> {
        let def = gem_with_tags(0, 0, 0, &["melee", "projectile", "area", "spell"])?;
        let cfg = with_gem_types(EvalConfig::default(), Some(&def));
        for name in ["Melee", "Projectile", "Area"] {
            assert!(cfg.skill_types.contains(&skill_type_id(name)), "{name}");
        }
        assert!(cfg.keyword_flags.contains(KeywordFlags::SPELL));
        let plain = with_gem_types(EvalConfig::default(), Some(&gem(0, 0, 0)?));
        assert!(plain.skill_types.is_empty());
        Ok(())
    }
}
