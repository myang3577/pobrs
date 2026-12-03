//! Gem effects: enabled skill groups, level/quality stats, and `SkillStatMap` conversion.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{GemSpec, SkillGroup};
use pob_core::mod_db::{EvalConfig, KeywordFlags, ModStore, ModValue};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::{GameDataBundle, SkillDef, SkillLevelDef};

use super::skill_types::skill_type_id;
use super::socket_quality;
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

impl<'a> GemEffect<'a> {
    /// Level data of the gem level, or of the highest level below it.
    pub(in crate::calc) fn level_def(&self) -> Option<&'a SkillLevelDef> {
        let levels = &self.skill.levels;
        levels
            .iter()
            .find(|l| l.level == self.level)
            .or_else(|| levels.iter().rfind(|l| l.level <= self.level))
            .or_else(|| levels.first())
    }
}

/// Skill type ids for all known `SkillType` names in `types`.
pub(in crate::calc) fn type_ids_of(types: &BTreeSet<String>) -> BTreeSet<u32> {
    types.iter().filter_map(|t| skill_type_id(t)).collect()
}

/// Maps active skill types onto `KeywordFlags`, preserving `initial` bits.
pub(in crate::calc) fn skill_keywords(
    types: &BTreeSet<String>,
    mut keywords: KeywordFlags,
) -> KeywordFlags {
    const TYPE_KEYWORDS: [(&str, KeywordFlags); 17] = [
        ("Physical", KeywordFlags::PHYSICAL),
        ("Fire", KeywordFlags::FIRE),
        ("Cold", KeywordFlags::COLD),
        ("Lightning", KeywordFlags::LIGHTNING),
        ("Chaos", KeywordFlags::CHAOS),
        ("Aura", KeywordFlags::AURA),
        ("AppliesCurse", KeywordFlags::CURSE),
        ("Warcry", KeywordFlags::WARCRY),
        ("Movement", KeywordFlags::MOVEMENT),
        ("Vaal", KeywordFlags::VAAL),
        ("Minion", KeywordFlags::MINION),
        ("Brand", KeywordFlags::BRAND),
        ("Totem", KeywordFlags::TOTEM),
        ("SummonsTotem", KeywordFlags::TOTEM),
        ("Trap", KeywordFlags::TRAP),
        ("Mine", KeywordFlags::MINE),
        ("Damage", KeywordFlags::HIT),
    ];
    let is_attack = types.contains("Attack");
    for (name, kw) in TYPE_KEYWORDS {
        if (name != "Damage" || !is_attack) && types.contains(name) {
            keywords |= kw;
        }
    }
    keywords
}

/// An enabled socket group: active skills and the supports linked to them.
#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct GemGroup<'a> {
    pub(in crate::calc) slot: Option<String>,
    /// Whether an item or other generated source granted the group.
    pub(in crate::calc) from_source: bool,
    pub(in crate::calc) actives: Vec<GemEffect<'a>>,
    /// Gem names in socket order, including disabled gems. The curse priority reads the socket
    /// of the gem with the name of the curse.
    pub(in crate::calc) gem_names: Vec<String>,
    pub(in crate::calc) supports: Vec<GemEffect<'a>>,
}

/// Returns true when a skill has any `GlobalEffect` modifier in its `stat_map`
/// (`hasGlobalEffect`, `Data.lua:74-79`). Skill types do not count.
pub(in crate::calc) fn has_global_effect(skill: &SkillDef) -> bool {
    skill.stat_sets.iter().any(|ss| {
        ss.stat_map.values().any(|mapping| {
            mapping
                .mods
                .iter()
                .chain(mapping.groups.iter().flat_map(|g| &g.mods))
                .any(|t| t.tags.iter().any(|tag| tag.tag_type == "GlobalEffect"))
        })
    })
}

pub(in crate::calc) fn resolve_gem_skills<'a>(
    data: &'a GameDataBundle,
    spec: &GemSpec,
) -> Vec<(&'a SkillDef, bool)> {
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
/// Extra support gems granted to a socket group by `ExtraSupport` modifiers (e.g. item mods) and
/// by its imbued support.
pub(in crate::calc) fn extra_supports<'a>(
    db: &dyn ModStore,
    data: &'a GameDataBundle,
    group: &SkillGroup,
) -> Vec<GemEffect<'a>> {
    let Some(slot) = group.slot.as_deref() else {
        return Vec::new();
    };
    let cfg = EvalConfig {
        slot_name: Some(effective_slot(slot)),
        ..EvalConfig::default()
    };
    let imbued = imbued_supports(data, group.imbued_support.as_deref());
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
        .chain(imbued)
        .collect()
}

/// Support effects of a socket group imbued support at level 1 and quality 0.
///
/// Upstream matches the gem name with or without the " Support" suffix, and also adds a support
/// `secondaryGrantedEffect`. An unknown name or a non-support gem has no effect.
fn imbued_supports<'a>(data: &'a GameDataBundle, name: Option<&str>) -> Vec<GemEffect<'a>> {
    let Some(name) = name else {
        return Vec::new();
    };
    let gem = data
        .gem_by_name(&format!("{name} Support"))
        .or_else(|| data.gem_by_name(name))
        .filter(|gem| gem.is_support);
    gem.into_iter()
        .flat_map(|gem| {
            [
                Some(gem.granted_effect_id.as_str()),
                gem.secondary_granted_effect_id.as_deref(),
            ]
        })
        .flatten()
        .filter_map(|id| data.skill_by_id(id))
        .filter(|skill| skill.is_support)
        .map(|skill| GemEffect {
            skill,
            level: 1,
            quality: 0,
            enable_global: true,
        })
        .collect()
}

/// Name of the gem of a socket (`gemData.name`), or the name of the gem spec.
fn gem_name<'a>(data: &'a GameDataBundle, spec: &'a GemSpec) -> &'a str {
    spec.gem_id
        .as_deref()
        .and_then(|id| data.gem_by_id(id))
        .or_else(|| data.gem_by_name(&spec.name_spec))
        .map_or(spec.name_spec.as_str(), |gem| gem.name.as_str())
}

fn collect_group<'a>(
    doc: &pob_core::build_xml::BuildDocument,
    group: &SkillGroup,
    data: &'a GameDataBundle,
    db: &dyn ModStore,
) -> GemGroup<'a> {
    let effective = group.slot.as_deref().map(effective_slot);
    let slot = effective.as_deref();
    let mut out = GemGroup {
        slot: effective.clone(),
        from_source: group.source.is_some(),
        ..GemGroup::default()
    };
    out.gem_names = group
        .gems
        .iter()
        .map(|spec| gem_name(data, spec).to_owned())
        .collect();
    for (index, spec) in group.gems.iter().enumerate().filter(|(_, s)| s.enabled) {
        let socket_quality = socket_quality::bonus(doc, data, db, group, index);
        for (skill, global_enabled) in resolve_gem_skills(data, spec) {
            if !skill.is_support && has_global_effect(skill) && !global_enabled {
                continue;
            }
            let effect = GemEffect {
                skill,
                level: spec.level.unwrap_or(1) + level_bonus(db, skill, slot),
                quality: spec.quality.unwrap_or(0)
                    + quality_bonus(db, skill, slot)
                    + socket_quality,
                enable_global: global_enabled,
            };
            if skill.is_support {
                out.supports.push(effect);
            } else {
                out.actives.push(effect);
            }
        }
    }
    out.supports.extend(extra_supports(db, data, group));
    out
}

/// Slot name used to match item modifiers. Swap weapons use the names of the main slots
/// (`CalcSetup.lua:1688`).
pub(in crate::calc) fn effective_slot(slot: &str) -> String {
    slot.replace(" Swap", "")
}

/// Returns `true` when the socket group slot belongs to the active weapon set.
pub(in crate::calc) fn slot_in_active_set(slot: Option<&str>, use_second_weapon_set: bool) -> bool {
    let Some(slot) = slot else {
        return true;
    };
    let is_swap = if slot.starts_with("Weapon 1 Swap") || slot.starts_with("Weapon 2 Swap") {
        Some(true)
    } else if slot.starts_with("Weapon 1") || slot.starts_with("Weapon 2") {
        Some(false)
    } else {
        None
    };
    is_swap.is_none_or(|swap| swap == use_second_weapon_set)
}

/// Returns `true` when the active item set uses the second weapon set.
pub(in crate::calc) fn use_second_weapon_set(doc: &pob_core::build_xml::BuildDocument) -> bool {
    doc.item_sets
        .iter()
        .find(|set| set.id == doc.active_item_set)
        .or_else(|| doc.item_sets.first())
        .is_some_and(|set| set.use_second_weapon_set)
}

/// Collects the enabled groups of the active skill set, including gem level and quality bonuses.
pub(in crate::calc) fn enabled_groups<'a>(
    doc: &pob_core::build_xml::BuildDocument,
    data: &'a GameDataBundle,
    db: &dyn ModStore,
) -> Vec<GemGroup<'a>> {
    let use_second = use_second_weapon_set(doc);
    let set = doc
        .skill_sets
        .iter()
        .find(|set| set.id == doc.active_skill_set)
        .or_else(|| doc.skill_sets.first());
    set.iter()
        .flat_map(|set| &set.groups)
        .filter(|g| g.enabled && slot_in_active_set(g.slot.as_deref(), use_second))
        .map(|group| collect_group(doc, group, data, db))
        .collect()
}

fn eval_type_expr(expr: &[String], active_types: &BTreeSet<String>) -> bool {
    let mut stack: Vec<bool> = Vec::with_capacity(expr.len());
    for token in expr {
        match token.as_str() {
            "NOT" => {
                if let Some(top) = stack.last_mut() {
                    *top = !*top;
                }
            }
            "AND" | "OR" => {
                let (Some(rhs), Some(lhs)) = (stack.pop(), stack.pop()) else {
                    continue;
                };
                stack.push(if token == "AND" {
                    lhs && rhs
                } else {
                    lhs || rhs
                });
            }
            skill_type => stack.push(active_types.contains(skill_type)),
        }
    }
    stack.into_iter().any(std::convert::identity)
}

fn can_support_types(support: &SkillDef, types: &BTreeSet<String>) -> bool {
    let excluded = !support.exclude_skill_types.is_empty()
        && eval_type_expr(&support.exclude_skill_types, types);
    let required = support.require_skill_types.is_empty()
        || eval_type_expr(&support.require_skill_types, types);
    !excluded && required
}

/// Links compatible supports in a fixpoint loop (`CalcActiveSkill.lua`) and returns the linked
/// supports together with the active skill's effective `SkillType` set.
pub(in crate::calc) fn link_supports<'a>(
    candidates: &[GemEffect<'a>],
    active: &SkillDef,
) -> (Vec<GemEffect<'a>>, BTreeSet<String>) {
    let mut types: BTreeSet<String> = active.skill_types.iter().cloned().collect();
    let mut seen = vec![false; candidates.len()];
    while candidates.iter().enumerate().any(|(i, s)| {
        if seen[i] || !can_support_types(s.skill, &types) {
            return false;
        }
        seen[i] = true;
        types.extend(s.skill.add_skill_types.iter().cloned());
        true
    }) {}
    let linked = candidates
        .iter()
        .filter(|s| can_support_types(s.skill, &types))
        .cloned()
        .collect();
    (linked, types)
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
