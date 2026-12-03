//! Gem effects: enabled skill groups, level/quality stats, and `SkillStatMap` conversion.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{GemSpec, SkillGroup};
use pob_core::mod_db::{EvalConfig, KeywordFlags, ModStore, ModValue};
use pob_data_gen::constants::{GameConstantsBundle, StatModTemplate};
use pob_data_gen::game_data::{GameDataBundle, SkillDef, SkillLevelDef};

use super::skill_types::skill_type_id;
use super::socket_quality;
pub(in crate::calc) use super::stat_map::{GlobalEffectMeta, stat_map_entries, stat_map_mods};
pub(in crate::calc) use super::supports::group_supports;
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

/// Returns true when a skill has any `GlobalEffect` modifier in its `stat_map` or `base_mods`
/// (`hasGlobalEffect`, `Data.lua:1048-1062`). Skill types do not count.
pub(in crate::calc) fn has_global_effect(skill: &SkillDef) -> bool {
    let is_global = |t: &StatModTemplate| t.tags.iter().any(|tag| tag.tag_type == "GlobalEffect");
    skill.base_mods.iter().any(is_global)
        || skill.stat_sets.iter().any(|ss| {
            ss.stat_map.values().any(|mapping| {
                mapping
                    .mods
                    .iter()
                    .chain(mapping.groups.iter().flat_map(|g| &g.mods))
                    .any(is_global)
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

/// The active skill set of the build, or the first one.
pub(in crate::calc) fn active_skill_set(
    doc: &pob_core::build_xml::BuildDocument,
) -> Option<&pob_core::build_xml::SkillSet> {
    let first = doc.skill_sets.first();
    let active = doc
        .skill_sets
        .iter()
        .find(|set| set.id == doc.active_skill_set);
    active.or(first)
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
            if skill.is_support || (has_global_effect(skill) && !global_enabled) {
                continue;
            }
            out.actives.push(GemEffect {
                skill,
                level: spec.level.unwrap_or(1) + level_bonus(db, skill, slot),
                quality: spec.quality.unwrap_or(0)
                    + quality_bonus(db, skill, slot)
                    + socket_quality,
                enable_global: global_enabled,
            });
        }
    }
    out.supports = group_supports(doc, data, db, group);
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
    active_skill_set(doc)
        .iter()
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
    let has_type = |word: &str| {
        skill
            .skill_types
            .iter()
            .any(|t| t.eq_ignore_ascii_case(word))
    };
    let word_matches = |word: &str| match word {
        "skill" => !skill.is_support,
        "support" => skill.is_support,
        "aoe" => has_type("Area"),
        "elemental" => ["Fire", "Cold", "Lightning"].iter().any(|t| has_type(t)),
        _ => has_type(word),
    };
    let name = skill.name.to_lowercase();
    let plain_name = name.strip_prefix("vaal ").unwrap_or(&name);
    // Transfigured gems have the id of their base gem plus an `Alt<letter>` suffix.
    let base_id = skill
        .id
        .strip_suffix(|c: char| c.is_ascii_uppercase())
        .and_then(|id| id.strip_suffix("Alt"))
        .map(str::to_ascii_lowercase);
    let is_base_name = |keyword: &str| {
        base_id.as_deref().is_some_and(|id| {
            let squashed: String = keyword
                .chars()
                .filter(char::is_ascii_alphanumeric)
                .collect();
            squashed == id
        })
    };
    // A multi-word keyword such as "lightning spell" needs every word to match. The name tests
    // match `calcLib.gemIsType`: the gem name, the name without "vaal ", or the base gem.
    let matches = |keyword: &str| {
        keyword == "all"
            || keyword == name
            || keyword == plain_name
            || is_base_name(keyword)
            || keyword.split_whitespace().all(word_matches)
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

#[cfg(test)]
mod tests {
    use pob_core::mod_db::ModDB;
    use serde_json::json;

    use super::*;

    fn skill(base_mods: &serde_json::Value) -> SkillDef {
        serde_json::from_value(json!({
            "id": "Test", "name": "Test", "is_support": false, "cast_time": null,
            "base_effectiveness": null, "incremental_effectiveness": null,
            "damage_effectiveness": null, "skill_types": [], "require_skill_types": [],
            "add_skill_types": [], "exclude_skill_types": [], "levels": [], "stat_sets": [],
            "base_mods": base_mods,
        }))
        .unwrap_or_else(|e| unreachable!("{e}"))
    }

    fn base_mod(tag_type: &str) -> serde_json::Value {
        json!({"name": "Speed", "mod_type": "MORE", "value": 10, "flags": 0,
            "keyword_flags": 0, "tags": [{"type": tag_type}]})
    }

    #[test]
    fn global_effect_tag_in_base_mods_counts() {
        assert!(has_global_effect(&skill(&json!([base_mod(
            "GlobalEffect"
        )]))));
        assert!(!has_global_effect(&skill(&json!([base_mod("Condition")]))));
        assert!(!has_global_effect(&skill(&json!([]))));
    }

    fn named(id: &str, name: &str, is_support: bool, types: &[&str]) -> SkillDef {
        let mut def = skill(&json!([]));
        def.id = id.into();
        def.name = name.into();
        def.is_support = is_support;
        def.skill_types = types.iter().map(|t| (*t).to_owned()).collect();
        def
    }

    fn level_bonus_of(line: &str, def: &SkillDef) -> u32 {
        let mut db = ModDB::new();
        db.add_list(&crate::mod_parser::parse_mod(line).mods);
        level_bonus(&db, def, None)
    }

    #[test]
    fn gem_level_keywords_exclude_supports_and_name_prefixes() {
        let fire_support = named("SupportFirePen", "Fire Penetration", true, &["Fire"]);
        let echo = named("SupportSpellEcho", "Spell Echo", true, &[]);
        let fireball = named("Fireball", "Fireball", false, &["Fire", "Spell"]);
        for line in [
            "+1 to Level of all Fire Skill Gems",
            "+1 to Level of all Skill Gems",
        ] {
            assert_eq!(level_bonus_of(line, &fire_support), 0, "{line}");
            assert_eq!(level_bonus_of(line, &echo), 0, "{line}");
            assert_eq!(level_bonus_of(line, &fireball), 1, "{line}");
        }
    }

    #[test]
    fn gem_level_name_keyword_matches_exact_vaal_and_transfigured_names() {
        let line = "+1 to Level of all Arc Gems";
        assert_eq!(level_bonus_of(line, &named("Arc", "Arc", false, &[])), 1);
        assert_eq!(
            level_bonus_of(line, &named("VaalArc", "Vaal Arc", false, &[])),
            1
        );
        let alt = named("ArcAltX", "Arc of Surging", false, &[]);
        assert_eq!(level_bonus_of(line, &alt), 1);
        let other = named("Arctic", "Arctic Armour", false, &[]);
        assert_eq!(level_bonus_of(line, &other), 0);
    }
}
