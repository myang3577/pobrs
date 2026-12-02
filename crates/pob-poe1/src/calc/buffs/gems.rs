//! Gem effects: enabled skill groups, level/quality stats, and `SkillStatMap` conversion.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::GemSpec;
use pob_core::mod_db::{EvalConfig, ModStore, ModValue};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::{GameDataBundle, SkillDef, SkillLevelDef};

use super::skill_types::skill_type_id;
pub(in crate::calc) use super::stat_map::{GlobalEffectMeta, stat_map_entries, stat_map_mods};
use crate::calc::modlib::round;

/// Fallbacks of `SkillDamageBaseEffectiveness` and `SkillDamageIncrementalEffectiveness`.
const BASE_EFFECTIVENESS: f64 = 3.885_209;
const INCREMENTAL_EFFECTIVENESS: f64 = 0.360_246;
/// `statInterpolation` value that scales a stat with the damage effectiveness of the gem level.
const EFFECTIVENESS_INTERPOLATION: u8 = 3;

/// One gem of an enabled socket group at its effective level and quality.
#[derive(Debug, Clone)]
pub(in crate::calc) struct GemEffect<'a> {
    pub(in crate::calc) skill: &'a SkillDef,
    pub(in crate::calc) level: u32,
    pub(in crate::calc) quality: u32,
    pub(in crate::calc) enable_global: bool,
}

impl GemEffect<'_> {
    /// Returns true when the skill has the skill type.
    pub(in crate::calc) fn has_type(&self, name: &str) -> bool {
        self.skill.skill_types.iter().any(|t| t == name)
    }

    /// Skill type ids of the skill for all known `SkillType` names.
    pub(in crate::calc) fn type_ids(&self) -> BTreeSet<u32> {
        self.skill
            .skill_types
            .iter()
            .filter_map(|t| skill_type_id(t))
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

/// Returns true when a skill has any `GlobalEffect` modifier in its `stat_map` or is a Vaal buff.
fn has_global_effect(skill: &SkillDef) -> bool {
    let in_stat_map = skill.stat_sets.iter().any(|ss| {
        ss.stat_map.values().any(|mapping| {
            mapping
                .mods
                .iter()
                .chain(mapping.groups.iter().flat_map(|g| &g.mods))
                .any(|t| t.tags.iter().any(|tag| tag.tag_type == "GlobalEffect"))
        })
    });
    in_stat_map
        || skill
            .skill_types
            .iter()
            .any(|t| matches!(t.as_str(), "Aura" | "Buff" | "Herald" | "Banner" | "Vaal"))
}

fn resolve_gem_skills<'a>(data: &'a GameDataBundle, spec: &GemSpec) -> Vec<(&'a SkillDef, bool)> {
    let gem = spec
        .gem_id
        .as_deref()
        .and_then(|id| data.gem_by_id(id))
        .or_else(|| data.gem_by_name(&spec.name_spec));
    if let Some(gem) = gem
        && let Some(sec_id) = gem.secondary_granted_effect_id.as_deref()
    {
        let mut out = Vec::new();
        if let Some(primary) = data.skill_by_id(&gem.granted_effect_id) {
            out.push((primary, spec.enable_global1));
        }
        if let Some(secondary) = data.skill_by_id(sec_id) {
            out.push((secondary, spec.enable_global2));
        }
        return out;
    }
    let skill = spec
        .skill_id
        .as_deref()
        .and_then(|id| data.skill_by_id(id))
        .or_else(|| gem.and_then(|g| data.skill_for_gem(g)));
    skill
        .into_iter()
        .map(|s| (s, spec.enable_global1))
        .collect()
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "extra support gem levels are small non-negative integers"
)]
/// Extra support gems granted to a socket group by `ExtraSupport` modifiers (e.g. item mods).
pub(in crate::calc) fn extra_supports<'a>(
    db: &dyn ModStore,
    data: &'a GameDataBundle,
    slot: Option<&str>,
) -> Vec<GemEffect<'a>> {
    let Some(slot) = slot else {
        return Vec::new();
    };
    let cfg = EvalConfig {
        slot_name: Some(slot.to_owned()),
        ..EvalConfig::default()
    };
    db.list(&["ExtraSupport"], &cfg)
        .iter()
        .filter_map(|v| match v {
            ModValue::ListEntry(entry) => Some(entry),
            _ => None,
        })
        .filter_map(|entry| {
            let Some(ModValue::Text(name)) = entry.get("name") else {
                return None;
            };
            let level = entry.get("level")?.as_number()?.max(1.0).round() as u32;
            let gem = data.gem_by_name(name).or_else(|| {
                data.gems
                    .iter()
                    .find(|g| g.is_support && g.name.eq_ignore_ascii_case(name))
            })?;
            let skill = data.skill_for_gem(gem)?;
            skill.is_support.then_some(GemEffect {
                skill,
                level,
                quality: 0,
                enable_global: true,
            })
        })
        .collect()
}

fn collect_group<'a>(
    group: &pob_core::build_xml::SkillGroup,
    data: &'a GameDataBundle,
    db: &dyn ModStore,
) -> GemGroup<'a> {
    let slot = group.slot.as_deref();
    let mut out = GemGroup::default();
    for spec in group.gems.iter().filter(|spec| spec.enabled) {
        for (skill, global_enabled) in resolve_gem_skills(data, spec) {
            if !skill.is_support && has_global_effect(skill) && !global_enabled {
                continue;
            }
            let effect = GemEffect {
                skill,
                level: spec.level.unwrap_or(1) + level_bonus(db, skill, slot),
                quality: spec.quality.unwrap_or(0) + quality_bonus(db, skill, slot),
                enable_global: global_enabled,
            };
            if skill.is_support {
                out.supports.push(effect);
            } else {
                out.actives.push(effect);
            }
        }
    }
    out.supports.extend(extra_supports(db, data, slot));
    out
}

/// Collects the enabled groups of the active skill set, including gem level and quality bonuses.
pub(in crate::calc) fn enabled_groups<'a>(
    doc: &pob_core::build_xml::BuildDocument,
    data: &'a GameDataBundle,
    db: &dyn ModStore,
) -> Vec<GemGroup<'a>> {
    let set = doc
        .skill_sets
        .iter()
        .find(|set| set.id == doc.active_skill_set)
        .or_else(|| doc.skill_sets.first());
    set.iter()
        .flat_map(|set| &set.groups)
        .filter(|g| g.enabled)
        .map(|group| collect_group(group, data, db))
        .collect()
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

fn add_quality_stats(gem: &GemEffect<'_>, stats: &mut BTreeMap<String, f64>) {
    if gem.quality == 0 {
        return;
    }
    for q in &gem.skill.quality_stats {
        if !q.stat_set_indexes.is_empty() && !q.stat_set_indexes.contains(&0) {
            continue;
        }
        let added = (q.per_quality * f64::from(gem.quality)).trunc();
        if added != 0.0 {
            *stats.entry(q.stat.clone()).or_insert(0.0) += added;
        }
    }
}

fn add_set_level_stats(
    gem: &GemEffect<'_>,
    set: &pob_data_gen::game_data::StatSetDef,
    constants: Option<&GameConstantsBundle>,
    stats: &mut BTreeMap<String, f64>,
) {
    let Some(level) = set
        .levels
        .iter()
        .find(|l| l.level == gem.level)
        .or_else(|| set.levels.iter().rfind(|l| l.level <= gem.level))
        .or_else(|| set.levels.first())
    else {
        return;
    };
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

/// Stat values of a gem level and quality (`calcLib.buildSkillInstanceStats`).
pub(in crate::calc) fn level_stats(
    gem: &GemEffect<'_>,
    constants: Option<&GameConstantsBundle>,
) -> BTreeMap<String, f64> {
    let mut stats = BTreeMap::new();
    add_quality_stats(gem, &mut stats);
    let Some(set) = gem.skill.stat_sets.first() else {
        return stats;
    };
    add_set_level_stats(gem, set, constants, &mut stats);
    for constant in &set.constant_stats {
        *stats.entry(constant.key.clone()).or_insert(0.0) += constant.value;
    }
    stats
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "gem property bonuses are small and clamped to zero"
)]
fn gem_property(db: &dyn ModStore, skill: &SkillDef, slot: Option<&str>, key: &str) -> u32 {
    let matches = |keyword: &str| {
        keyword == "all"
            || skill
                .skill_types
                .iter()
                .any(|t| t.eq_ignore_ascii_case(keyword))
    };
    let cfg = EvalConfig {
        slot_name: slot.map(str::to_owned),
        ..EvalConfig::default()
    };
    let total: f64 = db
        .list(&["GemProperty"], &cfg)
        .iter()
        .filter_map(|value| match value {
            ModValue::ListEntry(entry) => Some(entry),
            _ => None,
        })
        .filter(|entry| matches!(entry.get("key"), Some(ModValue::Text(k)) if k == key))
        .filter(|entry| matches!(entry.get("keyword"), Some(ModValue::Text(k)) if matches(k)))
        .filter_map(|entry| entry.get("value")?.as_number())
        .sum();
    total.max(0.0).round() as u32
}

/// Extra gem levels from `GemProperty` modifiers such as "+1 to Level of all Spell Skill Gems".
pub(in crate::calc) fn level_bonus(db: &dyn ModStore, skill: &SkillDef, slot: Option<&str>) -> u32 {
    gem_property(db, skill, slot, "level")
}

/// Extra gem quality from `GemProperty` modifiers.
pub(in crate::calc) fn quality_bonus(
    db: &dyn ModStore,
    skill: &SkillDef,
    slot: Option<&str>,
) -> u32 {
    gem_property(db, skill, slot, "quality")
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "support level/quality bonuses are small non-negative integers"
)]
/// Extra active gem level or quality from linked support `SupportedGemProperty` modifiers.
pub(in crate::calc) fn support_gem_bonus(db: &dyn ModStore, cfg: &EvalConfig, key: &str) -> u32 {
    let total: f64 = db
        .list(&["SupportedGemProperty"], cfg)
        .iter()
        .filter_map(|v| match v {
            ModValue::ListEntry(entry) => Some(entry),
            _ => None,
        })
        .filter(|e| matches!(e.get("key"), Some(ModValue::Text(k)) if k == key))
        .filter(
            |e| matches!(e.get("keyword"), Some(ModValue::Text(k)) if k == "grants_active_skill"),
        )
        .filter_map(|e| e.get("value")?.as_number())
        .sum();
    total.max(0.0).round() as u32
}
