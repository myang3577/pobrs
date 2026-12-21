//! Stat values of a skill instance at a gem level and quality (`calcLib.buildSkillInstanceStats`).

pub(in crate::calc) mod decay;

mod flags;
mod selections;

pub(in crate::calc) use flags::base_flags;
pub(in crate::calc::skill) use selections::selected_stat_set;
pub(in crate::calc) use selections::{
    resolved_index, selected_stat_set_index, with_valid_stat_sets,
};

use std::collections::BTreeMap;

use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{SkillDef, SkillLevelDef, StatLevelDef, StatSetDef};

/// Returns the level definition that applies at `level`: the exact level, else the highest below.
fn level_requirement(skill: &SkillDef, level: u32) -> f64 {
    level_def(skill, level).map_or(1.0, |l| f64::from(l.level_requirement))
}

/// Value of a stat with effectiveness interpolation (type 3).
fn effectiveness_value(set: &StatSetDef, actor_level: f64, raw: f64, base: f64) -> f64 {
    let incremental = set.incremental_effectiveness.unwrap_or(0.0);
    let dmg_incremental = set.damage_incremental_effectiveness.unwrap_or(0.0);
    let available = base
        * set.base_effectiveness.unwrap_or(1.0)
        * (1.0 + incremental * (actor_level - 1.0))
        * (1.0 + dmg_incremental).powf(actor_level - 1.0);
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

/// Adds the quality stats. Builds with `GemlingQuality` also get the alternate quality stats
/// (`CalcTools.lua:170`).
fn add_quality_stats(
    skill: &SkillDef,
    quality: u32,
    include_alt_quality: bool,
    stats: &mut BTreeMap<String, f64>,
) {
    if quality == 0 {
        return;
    }
    let alt = if include_alt_quality {
        skill.alt_quality_stats.as_slice()
    } else {
        &[]
    };
    for q in skill.quality_stats.iter().chain(alt) {
        let added = (q.per_quality * f64::from(quality)).trunc();
        if added != 0.0 {
            *stats.entry(q.stat.clone()).or_insert(0.0) += added;
        }
    }
}

fn interpolated_stat_value(
    skill: &SkillDef,
    set: &StatSetDef,
    level_def: Option<&StatLevelDef>,
    index: usize,
    level: u32,
    (own_actor, minion_level): (f64, Option<f64>),
    effectiveness_base: f64,
) -> f64 {
    let raw = level_def
        .and_then(|l| l.values.get(index).copied())
        .unwrap_or(1.0);
    let kind = level_def.and_then(|l| l.stat_interpolation.get(index).copied());
    let row_actor = level_def.and_then(|l| l.actor_level).unwrap_or(own_actor);
    // The level of a minion replaces the actor level of a stat set with few levels.
    let actor = minion_level
        .filter(|_| set.levels.len() < 5)
        .unwrap_or(row_actor);
    match kind {
        Some(3) => effectiveness_value(set, actor, raw, effectiveness_base),
        Some(2) => linear_value(skill, set, index, level, actor),
        _ => raw,
    }
}

/// Stat values of a skill instance at `level` and `quality` (`calcLib.buildSkillInstanceStats`).
/// `minion_level` is the level of the minion that uses the skill.
pub(in crate::calc) fn instance_stats(
    skill: &SkillDef,
    set: &StatSetDef,
    level: u32,
    quality: u32,
    include_alt_quality: bool,
    effectiveness_base: f64,
    minion_level: Option<f64>,
) -> BTreeMap<String, f64> {
    let mut stats = BTreeMap::new();
    add_quality_stats(skill, quality, include_alt_quality, &mut stats);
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
            (own_actor, minion_level),
            effectiveness_base,
        );
        *stats.entry(key.clone()).or_insert(0.0) += value;
    }
    for constant in &set.constant_stats {
        *stats.entry(constant.key.clone()).or_insert(0.0) += constant.value;
    }
    stats
}

/// Stat values of stat set `set` of `skill` at gem `level` and `quality` without other gems,
/// items, or level bonuses: upstream `calcLib.buildSkillInstanceStats`.
#[must_use]
pub fn gem_instance_stats(
    skill: &SkillDef,
    set: &StatSetDef,
    level: u32,
    quality: u32,
    include_alt_quality: bool,
    constants: &Poe2Constants,
) -> BTreeMap<String, f64> {
    let base = constants.game_constants.skill_damage_base_effectiveness;
    instance_stats(skill, set, level, quality, include_alt_quality, base, None)
}

/// Returns the level definition of `skill` at `level`: exact match, else highest below, else first.
pub(in crate::calc) fn level_def(skill: &SkillDef, level: u32) -> Option<&SkillLevelDef> {
    skill
        .levels
        .iter()
        .find(|l| l.level == level)
        .or_else(|| skill.levels.iter().rfind(|l| l.level <= level))
        .or_else(|| skill.levels.first())
}

/// Row value of `skill` at `level`. Upstream copies the stat set level row over the skill level
/// row, so a value of the stat set row replaces the one of the skill row
/// (`CalcActiveSkill.lua:816-821`).
fn stat_set_row_value(
    skill: &SkillDef,
    stat_set_index: usize,
    level: u32,
    stat_set_value: impl Fn(&StatLevelDef) -> Option<f64>,
    skill_value: impl Fn(&SkillLevelDef) -> Option<f64>,
) -> Option<f64> {
    skill
        .stat_sets
        .get(stat_set_index)
        .and_then(|set| set.levels.iter().find(|l| l.level == level))
        .and_then(stat_set_value)
        .or_else(|| level_def(skill, level).and_then(skill_value))
}

/// Base damage multiplier of `skill` at `level`.
pub(in crate::calc) fn base_multiplier(
    skill: &SkillDef,
    stat_set_index: usize,
    level: u32,
) -> Option<f64> {
    stat_set_row_value(
        skill,
        stat_set_index,
        level,
        |l| l.base_multiplier,
        |l| l.base_multiplier,
    )
}

/// Base crit chance of `skill` at `level`.
pub(in crate::calc) fn base_crit_chance(
    skill: &SkillDef,
    stat_set_index: usize,
    level: u32,
) -> Option<f64> {
    stat_set_row_value(
        skill,
        stat_set_index,
        level,
        |l| l.crit_chance,
        |l| l.crit_chance,
    )
}
