//! The chance of a pass to hit the enemy (`CalcOffence.lua:2850-2930` and `4801-4806`).

use pob_core::mod_db::EvalConfig;

use super::super::PassContext;
use super::super::accuracy::{HitChanceResult, attack_hit_chance, enemy_block_chance};
use super::super::skill_cfg::{is_fake_hit, is_weapon_attack};
use crate::calc::skill::SkillSetup;

/// Chance of a hand pass to hit the enemy.
pub(in crate::calc::offense) fn hit_chance_result(
    ctx: &PassContext<'_>,
    cfg: &EvalConfig,
) -> HitChanceResult {
    let is_attack = is_weapon_attack(cfg);
    let always_hits = ctx
        .setup
        .data
        .get("cannotBeEvaded")
        .is_some_and(|v| *v != 0.0);
    if is_attack && is_fake_hit(cfg) {
        // A fake hit cannot miss because it is not a hit (`CalcOffence.lua:2914-2916`).
        HitChanceResult {
            acc_hit: 100.0,
            hit_chance: 100.0,
            uncapped_acc_hit: None,
            ..attack_hit_chance(ctx.env, ctx.db, cfg, always_hits)
        }
    } else if is_attack {
        attack_hit_chance(ctx.env, ctx.db, cfg, always_hits)
    } else {
        let enemy_block = enemy_block_chance(ctx.env, ctx.db, cfg, false);
        HitChanceResult {
            acc_hit: 100.0,
            hit_chance: 100.0 * (1.0 - enemy_block / 100.0),
            uncapped_acc_hit: None,
            accuracy: None,
            enemy_block,
        }
    }
}

/// The chance to hit of the explosion of a killed enemy: its chance to explode
/// (`CalcOffence.lua:4801-4806`).
pub(in crate::calc::offense) fn explosion_hit_chance(setup: &SkillSetup) -> Option<f64> {
    let uses_chance = setup
        .data
        .get("hitChanceIsExplodeChance")
        .is_some_and(|value| *value != 0.0);
    setup
        .monster_explosion
        .filter(|_| uses_chance)
        .map(|explosion| explosion.chance)
}
