//! Active skill and support gems (`CalcActiveSkill.lua` and `CalcTools.lua` upstream): stat
//! interpolation, per-skill and shared `SkillStatMap` templates, quality stats, and support links.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::mod_db::Mod;
use pob_data_gen::constants::{GameConstantsBundle, StatModTemplate};
use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef, StatLevelDef, StatSetDef};
use serde_json::Value;

use super::items;
use super::setup::active_item_set;
use super::stat_map::{self, Sink};

/// The skill that the build marks as main skill, with the gems of its socket group.
pub(super) struct MainSkill<'a> {
    pub skill: &'a SkillDef,
    /// Gem instance of the skill. `None` for the default attack.
    pub gem: Option<&'a GemSpec>,
    /// Gems of the socket group, which can link supports. Empty for the default attack.
    pub group_gems: &'a [GemSpec],
}

/// Skill that a build without an active skill uses (`MeleeUnarmedPlayer` upstream).
const DEFAULT_ATTACK: &str = "MeleeUnarmedPlayer";

/// Returns the default attack, which upstream `CalcSetup` adds when no main skill exists.
pub(super) fn default_attack(data: &GameDataBundle) -> Option<MainSkill<'_>> {
    Some(MainSkill {
        skill: data.skill_by_id(DEFAULT_ATTACK)?,
        gem: None,
        group_gems: &[],
    })
}

/// Modifiers and data that an active skill and its supports add.
#[derive(Debug, Default)]
pub(super) struct SkillSetup {
    /// Modifiers for the skill modifier list (excluding `GlobalEffect` mods).
    pub mods: Vec<Mod>,
    /// `GlobalEffect` modifiers collected from the skill and its supports.
    pub global_mods: Vec<GlobalMod>,
    /// `SkillData` entries, for example `FireMin`.
    pub data: BTreeMap<String, f64>,
    /// Skill types of the active skill, including the types that supports add.
    pub types: BTreeSet<String>,
    /// Skill flags set by `stat_map` entries (`skillFlag`).
    pub skill_flags: BTreeSet<String>,
    /// Extra gem levels granted by linked supports (`SupportedGemProperty`).
    pub support_level_bonus: f64,
    /// Extra gem quality granted by linked supports (`SupportedGemProperty`).
    pub support_quality_bonus: u32,
    /// Names of the linked support gems.
    pub supports: Vec<String>,
}

/// One converted modifier tagged with a `GlobalEffect`.
#[derive(Debug, Clone)]
pub(super) struct GlobalMod {
    /// Effect type, for example `"Buff"`, `"Aura"`, `"Debuff"`, or `"Curse"`.
    pub effect_type: String,
    /// Effect name, or the owning skill name when omitted.
    pub effect_name: String,
    /// Optional condition required on the player for this buff to apply (`effectCond`).
    pub effect_cond: Option<String>,
    /// Converted modifier (including `ModTag::Unscalable` when `unscalable` is true).
    pub modifier: Mod,
}

/// Deterministic 32-bit FNV-1a id for a `PoE` 2 skill type name.
pub(super) fn skill_type_id(name: &str) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in name.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

/// Resolves the gem definition of a gem instance, if available.
pub(super) fn gem_def<'a>(data: &'a GameDataBundle, gem: &GemSpec) -> Option<&'a GemDef> {
    gem.gem_id
        .as_deref()
        .and_then(|id| data.gem_by_id(id))
        .or_else(|| data.gem_by_name(&gem.name_spec))
}

/// Resolves the skill of a gem instance.
pub(super) fn gem_skill<'a>(data: &'a GameDataBundle, gem: &GemSpec) -> Option<&'a SkillDef> {
    let by_id = gem.skill_id.as_deref().and_then(|id| data.skill_by_id(id));
    by_id.or_else(|| data.skill_for_gem(gem_def(data, gem)?))
}

/// Finds the main skill: the main active gem of the main socket group of the active skill set.
pub(super) fn find_main_skill<'a>(
    doc: &'a BuildDocument,
    data: &'a GameDataBundle,
) -> Option<MainSkill<'a>> {
    let set = active_skill_set(doc)?;
    let group: &SkillGroup = set.groups.get(
        usize::try_from(doc.meta.main_socket_group)
            .ok()?
            .checked_sub(1)?,
    )?;
    let index = usize::try_from(group.main_active_skill)
        .ok()?
        .checked_sub(1)?;
    group
        .gems
        .iter()
        .filter(|gem| gem.enabled)
        .filter_map(|gem| {
            let skill = gem_skill(data, gem)?;
            (!skill.is_support).then_some(MainSkill {
                skill,
                gem: Some(gem),
                group_gems: &group.gems,
            })
        })
        .nth(index)
}

/// Returns the active skill set, falling back to the first skill set.
pub(super) fn active_skill_set(doc: &BuildDocument) -> Option<&pob_core::build_xml::SkillSet> {
    doc.skill_sets
        .iter()
        .find(|set| set.id == doc.active_skill_set)
        .or_else(|| doc.skill_sets.first())
}

/// Returns the level definition that applies at `level`: the exact level, else the highest below.
fn level_requirement(skill: &SkillDef, level: u32) -> f64 {
    let exact = skill.levels.iter().find(|l| l.level == level);
    exact
        .or_else(|| skill.levels.iter().rfind(|l| l.level <= level))
        .or_else(|| skill.levels.first())
        .map_or(1.0, |l| f64::from(l.level_requirement))
}

/// Value of a stat with effectiveness interpolation (type 3).
fn effectiveness_value(set: &StatSetDef, actor_level: f64, raw: f64, base: f64) -> f64 {
    let incremental = set.incremental_effectiveness.unwrap_or(0.0);
    let available =
        base * set.base_effectiveness.unwrap_or(1.0) * (1.0 + incremental * (actor_level - 1.0));
    (available * raw).round()
}

/// Value of a stat with linear interpolation between two levels (type 2).
fn linear_value(skill: &SkillDef, set: &StatSetDef, index: usize, level: u32, actor: f64) -> f64 {
    let mut ordered: Vec<_> = set.levels.iter().collect();
    ordered.sort_by_key(|l| l.level);
    let Some(current) = ordered.iter().position(|l| l.level == level) else {
        return 1.0;
    };
    let value_of = |i: usize| ordered[i].values.get(index).copied().unwrap_or(1.0);
    let next = (current + 1).min(ordered.len() - 1);
    if next == current {
        return value_of(current).round();
    }
    let next_req = level_requirement(skill, ordered[next].level);
    let prev_req = level_requirement(skill, ordered[next - 1].level);
    let (prev, last) = (value_of(next - 1), value_of(next));
    if (next_req - prev_req).abs() < f64::EPSILON {
        return prev.round();
    }
    (prev + (last - prev) * (actor - prev_req) / (next_req - prev_req)).round()
}

fn add_quality_stats(
    skill: &SkillDef,
    set_index: u32,
    quality: u32,
    stats: &mut BTreeMap<String, f64>,
) {
    if quality == 0 {
        return;
    }
    for q in &skill.quality_stats {
        if q.stat_set_indexes.is_empty() || q.stat_set_indexes.contains(&set_index) {
            let added = (q.per_quality * f64::from(quality)).trunc();
            if added != 0.0 {
                *stats.entry(q.stat.clone()).or_insert(0.0) += added;
            }
        }
    }
}

fn interpolated_stat_value(
    skill: &SkillDef,
    set: &StatSetDef,
    level_def: Option<&StatLevelDef>,
    index: usize,
    level: u32,
    own_actor: f64,
    effectiveness_base: f64,
) -> f64 {
    let raw = level_def
        .and_then(|l| l.values.get(index).copied())
        .unwrap_or(1.0);
    let kind = level_def.and_then(|l| l.stat_interpolation.get(index).copied());
    let actor = if set.levels.len() < 5 {
        own_actor
    } else {
        level_def.and_then(|l| l.actor_level).unwrap_or(own_actor)
    };
    match kind {
        Some(3) => effectiveness_value(set, actor, raw, effectiveness_base),
        Some(2) => linear_value(skill, set, index, level, actor),
        _ => raw,
    }
}

/// Stat values of a skill instance at `level` and `quality` (`calcLib.buildSkillInstanceStats`).
pub(super) fn instance_stats(
    skill: &SkillDef,
    set: &StatSetDef,
    set_index: u32,
    level: u32,
    quality: u32,
    effectiveness_base: f64,
) -> BTreeMap<String, f64> {
    let mut stats = BTreeMap::new();
    add_quality_stats(skill, set_index, quality, &mut stats);
    let level_def = set
        .levels
        .iter()
        .find(|l| l.level == level)
        .or_else(|| set.levels.first());
    let own_actor = level_requirement(skill, level);
    for (index, key) in set.stat_keys.iter().enumerate() {
        let value = interpolated_stat_value(
            skill,
            set,
            level_def,
            index,
            level,
            own_actor,
            effectiveness_base,
        );
        *stats.entry(key.clone()).or_insert(0.0) += value;
    }
    for constant in &set.constant_stats {
        *stats.entry(constant.key.clone()).or_insert(0.0) += constant.value;
    }
    stats
}

/// Evaluates a skill type postfix expression (`calcLib.doesTypeExpressionMatch`).
fn does_type_expression_match(check_types: &[String], types: &BTreeSet<String>) -> bool {
    let mut stack: Vec<bool> = Vec::new();
    for token in check_types {
        match token.as_str() {
            "OR" => {
                let b = stack.pop().unwrap_or(false);
                if let Some(a) = stack.last_mut() {
                    *a |= b;
                }
            }
            "AND" => {
                let b = stack.pop().unwrap_or(false);
                if let Some(a) = stack.last_mut() {
                    *a &= b;
                }
            }
            "NOT" => {
                if let Some(a) = stack.last_mut() {
                    *a = !*a;
                }
            }
            name => stack.push(types.contains(name)),
        }
    }
    stack.into_iter().any(|b| b)
}

/// Returns whether `support` can support a skill with `types`
/// (`canGrantedEffectSupportActiveSkill`).
pub(super) fn can_support(support: &SkillDef, types: &BTreeSet<String>) -> bool {
    if !support.exclude_skill_types.is_empty()
        && does_type_expression_match(&support.exclude_skill_types, types)
    {
        return false;
    }
    support.require_skill_types.is_empty()
        || does_type_expression_match(&support.require_skill_types, types)
}

/// Links compatible supports from `group_gems` in a fixpoint loop and updates `types`.
pub(super) fn link_supports<'a>(
    group_gems: &'a [GemSpec],
    data: &'a GameDataBundle,
    types: &mut BTreeSet<String>,
) -> Vec<(&'a SkillDef, &'a GemSpec)> {
    let candidates: Vec<_> = group_gems
        .iter()
        .filter(|g| g.enabled)
        .filter_map(|g| Some((gem_skill(data, g).filter(|s| s.is_support)?, g)))
        .collect();
    let mut added = vec![false; candidates.len()];
    loop {
        let mut progress = false;
        for (i, (support, _)) in candidates.iter().enumerate() {
            if !added[i] && can_support(support, types) {
                added[i] = true;
                types.extend(support.add_skill_types.iter().cloned());
                progress = true;
            }
        }
        if !progress {
            break;
        }
    }
    candidates
        .into_iter()
        .zip(added)
        .filter_map(|(pair, ok)| ok.then_some(pair))
        .collect()
}

fn gem_matches_tag(tag_name: &str, active_gem: Option<&GemDef>, active_skill: &SkillDef) -> bool {
    let lower = tag_name.to_ascii_lowercase();
    active_gem.is_some_and(|g| g.tags.iter().any(|t| t.eq_ignore_ascii_case(&lower)))
        || active_skill
            .skill_types
            .iter()
            .any(|t| t.eq_ignore_ascii_case(tag_name))
}

fn gem_matches_template(
    tpl: &StatModTemplate,
    active_gem: Option<&GemDef>,
    active_skill: &SkillDef,
) -> bool {
    if tpl.name != "SupportedGemProperty" || tpl.mod_type != "LIST" {
        return false;
    }
    if tpl.value.get("keyword").and_then(Value::as_str) != Some("grants_active_skill") {
        return false;
    }
    tpl.tags.iter().all(|t| {
        if t.tag_type != "GemTag" {
            return false;
        }
        let mut list = stat_map::names(t, "gemTagList");
        list.extend(stat_map::text(t, "gemTag").map(str::to_owned));
        list.iter()
            .any(|tag| gem_matches_tag(tag, active_gem, active_skill))
    })
}

fn collect_support_bonuses(
    support: &SkillDef,
    spec: &GemSpec,
    active_gem: Option<&GemDef>,
    active_skill: &SkillDef,
    constants: Option<&GameConstantsBundle>,
    base_eff: f64,
) -> (f64, f64) {
    let Some(set) = support.stat_sets.first() else {
        return (0.0, 0.0);
    };
    let level = gem_level(support, Some(spec), 0.0);
    let quality = spec.quality.unwrap_or(0);
    let stats = instance_stats(support, set, 0, level, quality, base_eff);
    let mut level_bonus = 0.0;
    let mut quality_bonus = 0.0;
    for (stat, val) in stats {
        let Some(mapping) = set
            .stat_map
            .get(&stat)
            .or_else(|| constants.and_then(|c| c.skill_stat(&stat)))
        else {
            continue;
        };
        let scaled = mapping.scaled_value(val);
        for tpl in &mapping.mods {
            if !gem_matches_template(tpl, active_gem, active_skill) {
                continue;
            }
            match tpl.value.get("key").and_then(Value::as_str) {
                Some("level") => level_bonus += scaled,
                Some("quality") => quality_bonus += scaled,
                _ => {}
            }
        }
    }
    (level_bonus, quality_bonus)
}

/// Computes `(level_bonus, quality_bonus)` granted to the active gem by linked supports.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Gem quality bonuses are small non-negative integers."
)]
pub(super) fn support_gem_bonuses(
    linked: &[(&SkillDef, &GemSpec)],
    active_skill: &SkillDef,
    active_spec: Option<&GemSpec>,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    base_eff: f64,
) -> (f64, u32) {
    let active_gem = active_spec.and_then(|g| gem_def(data, g));
    let mut level_bonus = 0.0;
    let mut quality_bonus = 0.0;
    for (support, spec) in linked {
        let (dl, dq) =
            collect_support_bonuses(support, spec, active_gem, active_skill, constants, base_eff);
        level_bonus += dl;
        quality_bonus += dq;
    }
    (level_bonus, quality_bonus.max(0.0).trunc() as u32)
}

/// Level of a gem instance with `bonus` levels, kept inside the levels that the skill defines.
pub(super) fn gem_level(skill: &SkillDef, gem: Option<&GemSpec>, bonus: f64) -> u32 {
    let wanted = f64::from(gem.and_then(|g| g.level).unwrap_or(1)) + bonus;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The value is clamped to 1..=40."
    )]
    let wanted = wanted.clamp(1.0, 40.0).round() as u32;
    let highest = skill.levels.iter().map(|l| l.level).max().unwrap_or(1);
    wanted.min(highest).max(1)
}

/// Builds the modifiers of an active skill and its linked supports.
pub(super) fn build_skill(
    skill: &SkillDef,
    gem: Option<&GemSpec>,
    group_gems: &[GemSpec],
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    env_level_bonus: f64,
    collect_globals: bool,
) -> SkillSetup {
    let mut setup = SkillSetup {
        types: skill.skill_types.iter().cloned().collect(),
        ..SkillSetup::default()
    };
    let base = constants
        .and_then(|c| {
            c.game_constants
                .get("SkillDamageBaseEffectiveness")
                .copied()
        })
        .unwrap_or(1.0);
    let linked = link_supports(group_gems, data, &mut setup.types);
    for (support, _) in &linked {
        setup.supports.push(support.name.clone());
    }
    let (supp_lvl, supp_qual) = support_gem_bonuses(&linked, skill, gem, data, constants, base);
    setup.support_level_bonus = supp_lvl;
    setup.support_quality_bonus = supp_qual;
    let types = setup.types.clone();
    let level = gem_level(skill, gem, env_level_bonus + supp_lvl);
    let quality = gem.and_then(|g| g.quality).unwrap_or(0) + supp_qual;
    let mut all = vec![(skill, level, quality)];
    all.extend(
        linked
            .iter()
            .map(|(s, g)| (*s, gem_level(s, Some(g), 0.0), g.quality.unwrap_or(0))),
    );
    for (entry_skill, entry_level, entry_quality) in all {
        let source = format!("Skill:{}", entry_skill.id);
        let mut sink = Sink {
            owner_name: &entry_skill.name,
            source: &source,
            types: &types,
            collect_globals,
            only_globals: false,
            setup: &mut setup,
        };
        for (idx, set) in entry_skill.stat_sets.iter().enumerate() {
            if idx > 0 && !collect_globals {
                break;
            }
            let set_index = u32::try_from(idx).unwrap_or(u32::MAX);
            let stats = instance_stats(
                entry_skill,
                set,
                set_index,
                entry_level,
                entry_quality,
                base,
            );
            sink.only_globals = idx > 0;
            stat_map::merge_stats(set, &stats, constants, &mut sink);
        }
    }
    setup
}

/// Builds the modifiers of the main skill and the supports of its socket group.
pub(super) fn build(
    main: &MainSkill<'_>,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    level_bonus: f64,
) -> SkillSetup {
    build_skill(
        main.skill,
        main.gem,
        main.group_gems,
        data,
        constants,
        level_bonus,
        false,
    )
}

/// Enabled skill groups in the active skill set whose equipment slot is currently active.
pub(super) fn active_groups(doc: &BuildDocument) -> Vec<&SkillGroup> {
    let Some(set) = active_skill_set(doc) else {
        return Vec::new();
    };
    let second_set = active_item_set(doc).is_some_and(|s| s.use_second_weapon_set);
    set.groups
        .iter()
        .filter(|g| {
            g.enabled
                && g.slot
                    .as_deref()
                    .is_none_or(|slot| items::slot_in_use(slot, second_set))
        })
        .collect()
}
