//! Gem effects: enabled skill groups, level stats, and `SkillStatMap` conversion.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::GemSpec;
use pob_core::mod_db::{
    EvalConfig, KeywordFlags, Mod, ModFlags, ModStore, ModTag, ModType, ModValue,
};
use pob_data_gen::constants::{GameConstantsBundle, StatModTemplate};
use pob_data_gen::game_data::{GameDataBundle, SkillDef, SkillLevelDef};

use crate::calc::modlib::round;

/// Fallbacks of `SkillDamageBaseEffectiveness` and `SkillDamageIncrementalEffectiveness`.
const BASE_EFFECTIVENESS: f64 = 3.885_209;
const INCREMENTAL_EFFECTIVENESS: f64 = 0.360_246;
/// `statInterpolation` value that scales a stat with the damage effectiveness of the gem level.
const EFFECTIVENESS_INTERPOLATION: u8 = 3;

/// `SkillType` ids from `Data/Global.lua` that modifier tags query.
const SKILL_TYPE_IDS: [(&str, u32); 12] = [
    ("Attack", 1),
    ("Spell", 2),
    ("Buff", 5),
    ("Minion", 6),
    ("SummonsTotem", 26),
    ("Trapped", 33),
    ("RemoteMined", 36),
    ("Triggered", 37),
    ("Aura", 39),
    ("Channel", 48),
    ("Herald", 52),
    ("AppliesCurse", 69),
];

/// One gem of an enabled socket group at its effective level.
#[derive(Debug, Clone)]
pub(in crate::calc) struct GemEffect<'a> {
    pub(in crate::calc) skill: &'a SkillDef,
    pub(in crate::calc) level: u32,
}

impl GemEffect<'_> {
    /// Returns true when the skill has the skill type.
    pub(in crate::calc) fn has_type(&self, name: &str) -> bool {
        self.skill.skill_types.iter().any(|t| t == name)
    }

    /// Skill type ids of the skill for the types that modifier tags query.
    pub(in crate::calc) fn type_ids(&self) -> BTreeSet<u32> {
        SKILL_TYPE_IDS
            .iter()
            .filter(|(name, _)| self.has_type(name))
            .map(|(_, id)| *id)
            .collect()
    }

    /// Level data of the gem level, or of the highest level below it.
    pub(in crate::calc) fn level_def(&self) -> Option<&SkillLevelDef> {
        let levels = &self.skill.levels;
        levels
            .iter()
            .find(|l| l.level == self.level)
            .or_else(|| levels.iter().rfind(|l| l.level <= self.level))
            .or_else(|| levels.first())
    }
}

/// An enabled socket group: active skills and the supports linked to them.
#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct GemGroup<'a> {
    pub(in crate::calc) actives: Vec<GemEffect<'a>>,
    pub(in crate::calc) supports: Vec<GemEffect<'a>>,
}

fn skill_for<'a>(data: &'a GameDataBundle, spec: &GemSpec) -> Option<&'a SkillDef> {
    spec.skill_id
        .as_deref()
        .and_then(|id| data.skill_by_id(id))
        .or_else(|| {
            let gem = data.gem_by_name(&spec.name_spec)?;
            data.skill_for_gem(gem)
        })
}

/// Collects the enabled groups of the active skill set. `level_bonus` adds item and tree levels.
pub(in crate::calc) fn enabled_groups<'a>(
    doc: &pob_core::build_xml::BuildDocument,
    data: &'a GameDataBundle,
    level_bonus: &dyn Fn(&SkillDef) -> u32,
) -> Vec<GemGroup<'a>> {
    let set = doc
        .skill_sets
        .iter()
        .find(|set| set.id == doc.active_skill_set)
        .or_else(|| doc.skill_sets.first());
    let mut groups = Vec::new();
    for group in set.iter().flat_map(|set| &set.groups).filter(|g| g.enabled) {
        let mut out = GemGroup::default();
        for spec in group.gems.iter().filter(|spec| spec.enabled) {
            let Some(skill) = skill_for(data, spec) else {
                continue;
            };
            let effect = GemEffect {
                skill,
                level: spec.level.unwrap_or(1) + level_bonus(skill),
            };
            if skill.is_support {
                out.supports.push(effect);
            } else {
                out.actives.push(effect);
            }
        }
        groups.push(out);
    }
    groups
}

/// Returns true when the support can link to the active skill (`canGrantedEffectSupportActiveSkill`
/// without the nested type expressions).
pub(in crate::calc) fn supports(support: &SkillDef, active: &SkillDef) -> bool {
    let has = |name: &String| active.skill_types.contains(name);
    let required =
        support.require_skill_types.is_empty() || support.require_skill_types.iter().any(has);
    required && !support.exclude_skill_types.iter().any(has)
}

fn effectiveness(
    skill: &SkillDef,
    actor_level: f64,
    constants: Option<&GameConstantsBundle>,
) -> f64 {
    let get = |name: &str, fallback: f64| {
        constants
            .and_then(|c| c.game_constants.get(name).copied())
            .unwrap_or(fallback)
    };
    let base = get("SkillDamageBaseEffectiveness", BASE_EFFECTIVENESS);
    let incremental = get(
        "SkillDamageIncrementalEffectiveness",
        INCREMENTAL_EFFECTIVENESS,
    );
    (base + incremental * (actor_level - 1.0))
        * skill.base_effectiveness.unwrap_or(1.0)
        * (1.0 + skill.incremental_effectiveness.unwrap_or(0.0)).powf(actor_level - 1.0)
}

/// Stat values of a gem level (`calcLib.buildSkillInstanceStats`), without quality stats.
pub(in crate::calc) fn level_stats(
    gem: &GemEffect<'_>,
    constants: Option<&GameConstantsBundle>,
) -> BTreeMap<String, f64> {
    let mut stats = BTreeMap::new();
    let Some(set) = gem.skill.stat_sets.first() else {
        return stats;
    };
    let level = set
        .levels
        .iter()
        .find(|l| l.level == gem.level)
        .or_else(|| set.levels.iter().rfind(|l| l.level <= gem.level))
        .or_else(|| set.levels.first());
    if let Some(level) = level {
        let requirement = gem.level_def().map_or(1, |l| l.level_requirement);
        let actor = level.actor_level.unwrap_or_else(|| f64::from(requirement));
        for (index, key) in set.stat_keys.iter().enumerate() {
            let raw = level.values.get(index).copied().unwrap_or(1.0);
            let kind = level.stat_interpolation.get(index).copied().unwrap_or(1);
            let value = if kind == EFFECTIVENESS_INTERPOLATION {
                round(effectiveness(gem.skill, actor, constants) * raw)
            } else {
                raw
            };
            *stats.entry(key.clone()).or_insert(0.0) += value;
        }
    }
    for constant in &set.constant_stats {
        *stats.entry(constant.key.clone()).or_insert(0.0) += constant.value;
    }
    stats
}

fn mod_type(name: &str) -> Option<ModType> {
    Some(match name {
        "BASE" => ModType::Base,
        "INC" => ModType::Inc,
        "MORE" => ModType::More,
        "OVERRIDE" => ModType::Override,
        "FLAG" => ModType::Flag,
        "MAX" => ModType::Max,
        "MIN" => ModType::Min,
        _ => return None,
    })
}

/// Converts a `SkillStatMap` template. Templates with tags that the engine cannot evaluate yet
/// are dropped.
fn template_mod(template: &StatModTemplate, value: f64) -> Option<Mod> {
    let kind = mod_type(&template.mod_type)?;
    let value = match (&template.value, kind) {
        (_, ModType::Flag) => ModValue::Bool(true),
        (serde_json::Value::Null, _) => ModValue::Number(value),
        (serde_json::Value::Number(n), _) => ModValue::Number(n.as_f64()?),
        (serde_json::Value::Bool(b), _) => ModValue::Bool(*b),
        _ => return None,
    };
    let mut converted = Mod::new(&template.name, kind, value)
        .with_flags(ModFlags::from_bits(u64::from(template.flags)))
        .with_keyword_flags(KeywordFlags::from_bits(u64::from(template.keyword_flags)));
    for tag in &template.tags {
        let var = tag.fields.get("var").and_then(|v| v.as_str());
        converted = match (tag.tag_type.as_str(), var) {
            ("Condition", Some(var)) => converted.with_tag(ModTag::condition(var)),
            ("Multiplier", Some(var)) => converted.with_tag(ModTag::multiplier(var)),
            _ => return None,
        };
    }
    Some(converted)
}

/// Applies the global `SkillStatMap` to the stats of a gem.
pub(in crate::calc) fn stat_map_mods(
    stats: &BTreeMap<String, f64>,
    constants: &GameConstantsBundle,
    source: &str,
) -> Vec<Mod> {
    let mut mods = Vec::new();
    for (stat, value) in stats.iter().filter(|(_, value)| **value != 0.0) {
        let Some(mapping) = constants.skill_stat_map.get(stat) else {
            continue;
        };
        let scaled = mapping.scaled_value(*value);
        mods.extend(mapping.mods.iter().filter_map(|t| template_mod(t, scaled)));
        for group in &mapping.groups {
            let scaled = group.scaled_value(*value);
            mods.extend(group.mods.iter().filter_map(|t| template_mod(t, scaled)));
        }
    }
    mods.into_iter().map(|m| m.with_source(source)).collect()
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "gem level bonuses are small and clamped to zero"
)]
/// Extra gem levels from `GemProperty` modifiers such as "+1 to Level of all Spell Skill Gems".
pub(in crate::calc) fn level_bonus(db: &dyn ModStore, skill: &SkillDef) -> u32 {
    let matches = |keyword: &str| {
        keyword == "all"
            || skill
                .skill_types
                .iter()
                .any(|t| t.eq_ignore_ascii_case(keyword))
    };
    let total: f64 = db
        .list(&["GemProperty"], &EvalConfig::default())
        .iter()
        .filter_map(|value| match value {
            ModValue::ListEntry(entry) => Some(entry),
            _ => None,
        })
        .filter(|entry| matches!(entry.get("key"), Some(ModValue::Text(k)) if k == "level"))
        .filter(|entry| matches!(entry.get("keyword"), Some(ModValue::Text(k)) if matches(k)))
        .filter_map(|entry| entry.get("value")?.as_number())
        .sum();
    total.max(0.0).round() as u32
}
