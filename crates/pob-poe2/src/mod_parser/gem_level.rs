//! Parser for `+/-N to Level of all [<group>] Skills` modifier lines.

use std::collections::HashSet;

use pob_core::mod_db::{EvalConfig, KeywordFlags, Mod, ModTag, ModType};
use pob_data_gen::game_data::{GameDataBundle, GemDef};

use super::skill_names::SkillNames;
use super::tags::{condition, skill_type};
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
    cfg.skill_types.insert(name_type(&gem.name));
    for tag in &gem.tags {
        if let Some(name) = level_skill_type(tag) {
            cfg.skill_types.insert(skill_type_id(name));
        }
        cfg.skill_types.insert(tag_type(tag));
        if matches!(tag.as_str(), "fire" | "cold" | "lightning") {
            cfg.skill_types.insert(tag_type("elemental"));
        }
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

/// Pseudo skill type of a gem that has the gem tag `tag`.
fn tag_type(tag: &str) -> u32 {
    skill_type_id(&format!("GemTag:{tag}"))
}

/// Pseudo skill type of the gem with the name `name`.
fn name_type(name: &str) -> u32 {
    skill_type_id(&format!("GemName:{}", name.to_lowercase()))
}

/// Gem tags extracted from the loaded game data, plus `"elemental"` (the union of fire, cold,
/// and lightning that [`with_gem_types`] synthesizes).
#[derive(Default)]
pub(super) struct GemTags {
    tags: HashSet<Box<str>>,
}

impl GemTags {
    pub(super) fn from_bundle(data: &GameDataBundle) -> Self {
        let mut tags: HashSet<Box<str>> = data
            .gems
            .iter()
            .flat_map(|gem| gem.tags.iter())
            .map(|tag| tag.to_lowercase().into())
            .collect();
        tags.insert("elemental".into());
        Self { tags }
    }

    pub(super) fn len(&self) -> usize {
        self.tags.len()
    }

    fn contains(&self, word: &str) -> bool {
        self.tags.contains(word)
    }
}

/// Applies keyword flags, `SkillType` tags, or a `SkillName` tag to a `GemLevel` modifier.
fn apply_gem_level_group(
    gem_level: &mut Mod,
    group: &str,
    skills: &SkillNames,
    gem_tags: &GemTags,
) {
    let mut keywords = Vec::new();
    let mut tags = Vec::new();
    let is_skill = skills.contains_lower(group);
    for word in group.split_whitespace().filter(|_| !is_skill) {
        if let Some(keyword) = level_keyword(word) {
            keywords.push(keyword);
        } else if let Some(name) = level_skill_type(word) {
            tags.push(skill_type(name));
        } else if word == "corrupted" {
            tags.push(condition("GemCorrupted"));
        } else if gem_tags.contains(word) {
            tags.push(ModTag::SkillType {
                skill_type: tag_type(word),
                neg: false,
            });
        } else {
            gem_level.tags.push(gem_name_tag(group));
            return;
        }
    }
    match keywords.as_slice() {
        [] => {}
        [keyword] => gem_level.keyword_flags = *keyword,
        _ => gem_level.tags.push(ModTag::KeywordFlagAnd {
            keyword_flags: keywords.into_iter().fold(KeywordFlags::NONE, |a, b| a | b),
        }),
    }
    gem_level.tags.extend(tags);
    if is_skill {
        gem_level.tags.push(gem_name_tag(group));
    }
}

/// Tag of a modifier for all skills of the gem `name`.
fn gem_name_tag(name: &str) -> ModTag {
    ModTag::SkillType {
        skill_type: name_type(name),
        neg: false,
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

/// Parses `+/-N to Level of all [<group>] Skills` and `+/-N% to Quality of all Skills`.
pub(super) fn parse_gem_property(
    line: &str,
    skills: &SkillNames,
    gem_tags: &GemTags,
) -> Option<Vec<Mod>> {
    let signed = line.starts_with(['+', '-']);
    let (number, rest) = line.split_once(' ').filter(|_| signed)?;
    let number = number.trim_end_matches('%').parse::<f64>().ok()?;
    if rest == "to quality of all skills" {
        return Some(vec![Mod::number("ActiveGemQuality", ModType::Base, number)]);
    }
    let rest = rest.strip_prefix("to level of all ")?;
    let (rest, requirement) = split_requirement(rest);
    let rest = rest.strip_suffix(" gems").unwrap_or(rest);
    let rest = rest.strip_suffix('s').unwrap_or(rest);
    let group = rest.strip_suffix("skill")?.trim_end();
    let mut gem_level = Mod::number("GemLevel", ModType::Base, number);
    apply_gem_level_group(&mut gem_level, group, skills, gem_tags);
    if let Some(name) = requirement {
        gem_level.tags.push(skill_type(name));
    }
    Some(vec![gem_level])
}

#[cfg(test)]
mod tests {
    use super::*;
    use pob_core::mod_db::{ModDB, ModStore};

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
            "additional_granted_effect_ids": [], "granted_effect_display_order": [], "listing": "listed", "granted_effect_id": "G", "id": "G", "game_id": "G",
            "is_support": false, "name": "G", "natural_max_level": 20, "tag_string": "", "is_lineage": false,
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
        assert_eq!(types(&gem(0, 0, 0)?), [name_type("G")].into());
        assert!(
            with_gem_types(EvalConfig::default(), None)
                .skill_types
                .is_empty()
        );
        Ok(())
    }

    #[test]
    fn level_groups_match_gems_by_their_tags() -> Result<(), String> {
        let data = pob_fixtures::shipped_bundle(pob_core::Game::Poe2)?;
        let skills = SkillNames::from_bundle(data);
        let gem_tags = GemTags::from_bundle(data);
        let cold = gem_with_tags(0, 0, 0, &["cold", "herald"])?;
        let cfg = with_gem_types(EvalConfig::default(), Some(&cold));
        let level = |line: &str| {
            let mods = parse_gem_property(line, &skills, &gem_tags).unwrap_or_default();
            let db = ModDB::new();
            let kept = mods.iter().filter(|m| db.eval_mod(m, &cfg).is_some());
            kept.filter_map(|m| m.value.as_number()).sum::<f64>()
        };
        assert_eq!(level("+2 to level of all elemental skills"), 2.0);
        assert_eq!(level("+1 to level of all herald skill gems"), 1.0);
        assert_eq!(level("+3 to level of all mark skills"), 0.0);
        // All skills of a gem have its name.
        assert_eq!(level("+3 to level of all g skills"), 3.0);
        assert_eq!(level("+3 to level of all volcano skills"), 0.0);
        assert_eq!(level("+3 to level of all spell totem skills"), 0.0);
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
        assert_eq!(plain.skill_types, [name_type("G")].into());
        Ok(())
    }
}
