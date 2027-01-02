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

/// The rows of a stat set below and above `actor_level`. Monster skills without level
/// requirements scale between their rows by the level of the monster.
fn actor_level_rows<'a>(
    skill: &SkillDef,
    set: &'a StatSetDef,
    actor_level: f64,
) -> Option<(&'a StatLevelDef, Option<&'a StatLevelDef>)> {
    let has_gem_levels = match skill.levels.as_slice() {
        [_] => false,
        [_, second] => second.level_requirement != 0,
        _ => true,
    };
    if has_gem_levels || set.levels.len() < 2 {
        return None;
    }
    let is_below = |row: &StatLevelDef| row.actor_level.is_some_and(|level| level <= actor_level);
    let low = set.levels.iter().rev().find(|row| is_below(row));
    let low = low.or_else(|| set.levels.first())?;
    let above = |row: &&StatLevelDef| !is_below(row) && !std::ptr::eq(*row, low);
    Some((low, set.levels.iter().find(above)))
}

/// Value of the stat at `index` between the rows `low` and `high` (type 1).
fn value_between_rows(
    (low, high): (&StatLevelDef, Option<&StatLevelDef>),
    index: usize,
    actor_level: f64,
) -> Option<f64> {
    let value = *low.values.get(index)?;
    if low.stat_interpolation.get(index) != Some(&1) {
        return None;
    }
    let start = low.actor_level.unwrap_or(1.0);
    let scaled = high.and_then(|high| {
        let end = high.actor_level.filter(|end| *end > start)?;
        let share = (actor_level - start).max(0.0) / (end - start);
        Some((value + (high.values.get(index)? - value) * share).floor())
    });
    Some(scaled.unwrap_or(value))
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
        _ => minion_level
            .and_then(|level| {
                value_between_rows(actor_level_rows(skill, set, level)?, index, level)
            })
            .unwrap_or(raw),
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::instance_stats;
    use pob_data_gen::game_data::SkillDef;

    #[test]
    fn monster_stats_scale_between_rows_by_the_level_of_the_monster()
    -> Result<(), serde_json::Error> {
        let row = |level: u32, actor_level: f64, value: f64| {
            json!({ "level": level, "actor_level": actor_level, "stat_interpolation": [1],
                    "values": [value] })
        };
        let skill: SkillDef = serde_json::from_value(pob_fixtures::complete_skill(json!({
            "id": "Bite", "name": "Bite", "is_support": false, "cast_time": 1.0,
            "base_effectiveness": null, "incremental_effectiveness": null,
            "damage_effectiveness": null, "quality_stats": [], "alt_quality_stats": [],
            "skill_types": [], "require_skill_types": [], "add_skill_types": [],
            "exclude_skill_types": [], "side_bar": "show", "hidden": false,
            "levels": [{ "level": 1, "level_requirement": 0, "stat_interpolation": [],
                         "cost": {}, "reservation": {} }],
            "stat_sets": [{ "label": "Bite", "base_flags": [], "constant_stats": [],
                            "stat_keys": ["chance"], "stat_map": {}, "base_mods": [],
                            "levels": [row(1, 1.0, 10.0), row(2, 11.0, 15.0), row(3, 21.0, 40.0)] }]
        })))?;
        let chance = |level| {
            let stats = instance_stats(&skill, &skill.stat_sets[0], 1, 0, false, 1.0, level);
            stats.get("chance").copied()
        };
        assert_eq!(chance(Some(4.0)), Some(11.0));
        assert_eq!(chance(Some(11.0)), Some(15.0));
        assert_eq!(chance(Some(16.0)), Some(27.0));
        assert_eq!(chance(Some(80.0)), Some(40.0));
        // A skill without an actor level has the values of its own row.
        assert_eq!(chance(None), Some(10.0));
        Ok(())
    }
}
