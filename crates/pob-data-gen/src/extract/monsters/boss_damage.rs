//! Damage multiplier calculation for `PoE` 1 boss skills, porting `calcSkillDamage` from upstream
//! `Export/Scripts/bossData.lua`.

use std::collections::{BTreeMap, HashMap};

use super::boss_skills::{BossCtx, BossEnv, SkillRows};
use super::source::{BossSkillDirective, OldMethodDamage};
use crate::extract::skills::dat::Row;
use crate::game_data::BossSkillDamage;

pub(super) const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

type MinMaxDamage = (Option<f64>, Option<f64>);
type MinMaxDamageMap = HashMap<&'static str, MinMaxDamage>;

/// Computes base damage multipliers by damage type and optional Uber damage multiplier.
pub(super) fn compute_damage(
    env: &BossEnv<'_>,
    boss: &BossCtx,
    skill: &BossSkillDirective,
    rows: &SkillRows<'_>,
    damage_type: &str,
) -> Result<(BTreeMap<String, BossSkillDamage>, Option<f64>), String> {
    let rarity_mult = boss_rarity_mult(env, boss, damage_type);
    let extra_damage = compute_extra_damage_mults(skill, rows)?;
    if let Some(old) = &skill.old_method {
        return Ok(compute_old_method_damage(
            env,
            boss,
            skill,
            old,
            rarity_mult,
            extra_damage,
        ));
    }
    compute_new_method_damage(
        env,
        boss,
        skill,
        rows,
        damage_type,
        rarity_mult,
        extra_damage,
    )
}

fn boss_rarity_mult(env: &BossEnv<'_>, boss: &BossCtx, damage_type: &str) -> f64 {
    if !boss.is_unique {
        return 1.0;
    }
    if matches!(damage_type, "Melee" | "Projectile") {
        env.unique_attack_mult
    } else {
        env.unique_mult
    }
}

fn compute_extra_damage_mults(
    skill: &BossSkillDirective,
    rows: &SkillRows<'_>,
) -> Result<[f64; 2], String> {
    let mut extra_damage = [1.0_f64, 1.0_f64];
    let level_indices = std::iter::once(skill.skill_index).chain(skill.skill_index_uber);
    for (slot, level_1based) in level_indices.enumerate() {
        let level_row = level_row_1based(&rows.levels, level_1based, &skill.name)?;
        if let Some(val) = find_additional_stat(level_row, "active_skill_damage_+%_final")? {
            extra_damage[slot] = 1.0 + val / 100.0;
        }
    }
    if let Some(stages) = skill.stages {
        let stage_multi = find_constant_stat(
            rows.stat_set,
            "charged_blast_spell_damage_+%_final_per_stack",
        )?
        .map_or(1.0, |val| val / 100.0);
        let mult = 1.0 + stage_multi * f64::from(stages);
        extra_damage[0] *= mult;
        extra_damage[1] *= mult;
    }
    Ok(extra_damage)
}

fn compute_old_method_damage(
    env: &BossEnv<'_>,
    boss: &BossCtx,
    skill: &BossSkillDirective,
    old: &OldMethodDamage,
    rarity_mult: f64,
    extra_damage: [f64; 2],
) -> (BTreeMap<String, BossSkillDamage>, Option<f64>) {
    let monster_level = 84;
    let map_mult = if boss.map_boss {
        env.map_diff(monster_level)
    } else {
        1.0
    };
    let base_mult = skill.extra_damage_mult
        * extra_damage[0]
        * (boss.damage_mult / 100.0)
        * rarity_mult
        * map_mult
        / env.base_damage(monster_level - 1);

    let mut damage = BTreeMap::new();
    for kind in DAMAGE_TYPES {
        if let Some(entry) = old.damage.get(kind) {
            let range = if entry.range_percent == 0.0 {
                boss.damage_range / 100.0
            } else {
                entry.range_percent / 100.0
            };
            let mult = entry.base * base_mult;
            let min = mult * (1.0 - range);
            let max = mult * (1.0 + range);
            damage.insert(
                kind.to_owned(),
                BossSkillDamage {
                    lowest: min,
                    per_roll_percent: (max - min) / 100.0,
                },
            );
        }
    }

    let map_uber_ratio = if boss.map_boss {
        env.map_diff(monster_level + 1) / env.map_diff(monster_level)
    } else {
        1.0
    };
    let uber_mult_pct = if (extra_damage[0] - extra_damage[1]).abs() > f64::EPSILON {
        Some(100.0 * extra_damage[1] / extra_damage[0] * map_uber_ratio)
    } else if let Some(val) = old.uber_damage_mult_percent {
        Some(val * map_uber_ratio)
    } else if boss.map_boss {
        Some(100.0 * map_uber_ratio)
    } else {
        None
    };
    (damage, uber_mult_pct.map(|pct| pct / 100.0))
}

fn compute_new_method_damage(
    env: &BossEnv<'_>,
    boss: &BossCtx,
    skill: &BossSkillDirective,
    rows: &SkillRows<'_>,
    damage_type: &str,
    rarity_mult: f64,
    extra_damage: [f64; 2],
) -> Result<(BTreeMap<String, BossSkillDamage>, Option<f64>), String> {
    let mut base_min_max: [MinMaxDamageMap; 2] = [HashMap::new(), HashMap::new()];
    let base_row = level_row_1based(&rows.levels, skill.skill_index, &skill.name)?;
    read_level_base_damages(base_row, damage_type, &mut base_min_max[0])?;
    if let Some(uber_idx) = skill.skill_index_uber {
        let uber_row = level_row_1based(&rows.levels, uber_idx, &skill.name)?;
        read_level_base_damages(uber_row, damage_type, &mut base_min_max[1])?;
    }

    let monster_level = player_level_req_i32(base_row)?;
    let map_mult = if boss.map_boss {
        env.map_diff(monster_level)
    } else {
        1.0
    };
    let mult = skill.extra_damage_mult * extra_damage[0] * rarity_mult * map_mult
        / env.base_damage(monster_level);

    let mut damage = BTreeMap::new();
    for kind in DAMAGE_TYPES {
        if let Some(&(min_opt, max_opt)) = base_min_max[0].get(kind)
            && (min_opt.is_some() || max_opt.is_some())
        {
            let min = mult * min_opt.unwrap_or(0.0);
            let max = mult * max_opt.unwrap_or(0.0);
            damage.insert(
                kind.to_owned(),
                BossSkillDamage {
                    lowest: min,
                    per_roll_percent: (max - min) / 100.0,
                },
            );
        }
    }

    let uber_mult = match skill.skill_index_uber {
        Some(uber_idx) => compute_new_uber_mult(
            env,
            boss,
            &rows.levels,
            &skill.name,
            monster_level,
            uber_idx,
            &base_min_max,
        )?,
        None => None,
    };
    Ok((damage, uber_mult))
}

fn compute_new_uber_mult(
    env: &BossEnv<'_>,
    boss: &BossCtx,
    levels: &[Row<'_>],
    skill_name: &str,
    monster_level: i32,
    uber_idx: usize,
    base_min_max: &[MinMaxDamageMap; 2],
) -> Result<Option<f64>, String> {
    let uber_row = level_row_1based(levels, uber_idx, skill_name)?;
    let uber_level = player_level_req_i32(uber_row)?;
    let mut base_sum = 0.0;
    let mut uber_sum = 0.0;
    for kind in DAMAGE_TYPES {
        if let Some(&(min1, max1)) = base_min_max[0].get(kind)
            && (min1.is_some() || max1.is_some())
        {
            base_sum += min1.or(max1).unwrap_or(0.0);
            let (min2, max2) = base_min_max[1].get(kind).copied().unwrap_or((None, None));
            uber_sum += min2.or(max2).unwrap_or(0.0);
        }
    }
    let map_ratio = if boss.map_boss {
        env.map_diff(uber_level) / env.map_diff(monster_level)
    } else {
        1.0
    };
    let ratio = (uber_sum / env.base_damage(uber_level))
        / (base_sum / env.base_damage(monster_level))
        * map_ratio;
    Ok((!(0.85..=1.15).contains(&ratio)).then(|| (ratio * 100.0).ceil() / 100.0))
}

fn read_level_base_damages(
    level_row: Row<'_>,
    damage_type: &str,
    out: &mut MinMaxDamageMap,
) -> Result<(), String> {
    let float_stats = level_row.link_ids("FloatStats", "Stats")?;
    let resolved = level_row.ints("BaseResolvedValues")?;
    for (stat, &value) in float_stats.iter().zip(&resolved) {
        if let Some((kind, is_min)) = spell_damage_stat(stat) {
            let slot = out.entry(kind).or_insert((None, None));
            if is_min {
                slot.0 = Some(1.0 + value);
            } else {
                slot.1 = Some(1.0 + value);
            }
        }
    }
    if damage_type == "DamageOverTime" {
        for (stat, &value) in float_stats.iter().zip(&resolved) {
            if let Some(kind) = dot_damage_stat(stat) {
                let per_sec = 1.0 + value / 60.0;
                out.insert(kind, (Some(per_sec), Some(per_sec)));
            }
        }
    }
    Ok(())
}

fn spell_damage_stat(stat: &str) -> Option<(&'static str, bool)> {
    match stat {
        "spell_minimum_base_physical_damage" => Some(("Physical", true)),
        "spell_maximum_base_physical_damage" => Some(("Physical", false)),
        "spell_minimum_base_lightning_damage" => Some(("Lightning", true)),
        "spell_maximum_base_lightning_damage" => Some(("Lightning", false)),
        "spell_minimum_base_cold_damage" => Some(("Cold", true)),
        "spell_maximum_base_cold_damage" => Some(("Cold", false)),
        "spell_minimum_base_fire_damage" => Some(("Fire", true)),
        "spell_maximum_base_fire_damage" => Some(("Fire", false)),
        "spell_minimum_base_chaos_damage" => Some(("Chaos", true)),
        "spell_maximum_base_chaos_damage" => Some(("Chaos", false)),
        _ => None,
    }
}

fn dot_damage_stat(stat: &str) -> Option<&'static str> {
    match stat {
        "base_physical_damage_to_deal_per_minute" => Some("Physical"),
        "base_lightning_damage_to_deal_per_minute" => Some("Lightning"),
        "base_cold_damage_to_deal_per_minute" => Some("Cold"),
        "base_fire_damage_to_deal_per_minute" => Some("Fire"),
        "base_chaos_damage_to_deal_per_minute" => Some("Chaos"),
        _ => None,
    }
}

fn find_additional_stat(level_row: Row<'_>, target: &str) -> Result<Option<f64>, String> {
    let stats = level_row.link_ids("AdditionalStats", "Stats")?;
    let values = level_row.ints("AdditionalStatsValues")?;
    Ok(stats
        .iter()
        .zip(values)
        .find_map(|(stat, value)| (stat == target).then_some(value)))
}

fn find_constant_stat(stat_set: Row<'_>, target: &str) -> Result<Option<f64>, String> {
    let stats = stat_set.link_ids("ConstantStats", "Stats")?;
    let values = stat_set.ints("ConstantStatsValues")?;
    Ok(stats
        .iter()
        .zip(values)
        .find_map(|(stat, value)| (stat == target).then_some(value)))
}

fn level_row_1based<'a>(
    levels: &[Row<'a>],
    index_1based: usize,
    skill_name: &str,
) -> Result<Row<'a>, String> {
    index_1based
        .checked_sub(1)
        .and_then(|idx| levels.get(idx))
        .copied()
        .ok_or_else(|| format!("boss skill '{skill_name}' level index {index_1based} out of range"))
}

fn player_level_req_i32(level_row: Row<'_>) -> Result<i32, String> {
    let raw = level_row.float("PlayerLevelReq")?;
    let rounded = raw.round();
    if !rounded.is_finite() || !(1.0..=1000.0).contains(&rounded) {
        return Err(format!("invalid PlayerLevelReq {raw}"));
    }
    format!("{rounded:.0}")
        .parse::<i32>()
        .map_err(|err| format!("invalid PlayerLevelReq {raw}: {err}"))
}
