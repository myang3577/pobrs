//! Ailments whose chance depends on the damage of the hit and the ailment threshold of the enemy.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};
use pob_data_gen::constants::Poe2GameConstants;

use super::{AilmentEnv, IGNITE_SPEC, ailment_source_damage};
use crate::calc::damage::{HitPass, TYPES};
use crate::calc::offense::HandResult;
use crate::calc::offense::skill_cfg::is_fake_hit;

/// How the chance of a threshold ailment depends on the damage of a hit.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc::offense) struct ThresholdAilment {
    pub name: &'static str,
    pub scales_from: [bool; 5],
    /// Game constant of the chance multiplier, and its default.
    pub chance_multiplier: fn(&Poe2GameConstants) -> f64,
}

pub(in crate::calc::offense) const IGNITE_THRESHOLD: ThresholdAilment = ThresholdAilment {
    name: "Ignite",
    scales_from: IGNITE_SPEC.scales_from,
    chance_multiplier: |game| game.ignite_chance_multiplier,
};

pub(in crate::calc::offense) const SHOCK_THRESHOLD: ThresholdAilment = ThresholdAilment {
    name: "Shock",
    scales_from: [false, true, false, false, false],
    chance_multiplier: |game| game.shock_chance_multiplier,
};

impl ThresholdAilment {
    /// Shock chance uses the damage after mitigation. Flammability uses the damage before it.
    pub(in crate::calc::offense) fn mitigation(&self, hits: &HitPass, index: usize) -> f64 {
        if self.name == "Shock" {
            hits.effective_mult(index)
        } else {
            1.0
        }
    }

    /// Average damage of a hit and of a critical hit that the chance depends on.
    fn average_damage(&self, db: &dyn ModStore, cfg: &EvalConfig, hits: &HitPass) -> (f64, f64) {
        let mut mitigated = hits.clone();
        for index in 0..TYPES.len() {
            let mult = self.mitigation(hits, index);
            for damage in [
                &mut mitigated.stored_hit_min,
                &mut mitigated.stored_hit_max,
                &mut mitigated.stored_crit_min,
                &mut mitigated.stored_crit_max,
            ] {
                damage[index] *= mult;
            }
        }
        let (hit_min, hit_max, crit_min, crit_max) =
            ailment_source_damage(db, cfg, &mitigated, self.name, self.scales_from);
        (
            f64::midpoint(hit_min, hit_max),
            f64::midpoint(crit_min, crit_max),
        )
    }
}

/// Flammability on the enemy from the other hits of the skill. Each hit inflicts Flammability of
/// its own magnitude, and the total is the chance to Ignite.
fn other_flammability(ctx: &AilmentEnv<'_>, pass: &HandResult, (hit, crit): (f64, f64)) -> f64 {
    let hit_rate = pass.hit_chance / 100.0 * ctx.hit_speed * pass.dps_multiplier;
    let crit_chance = pass.crit_chance / 100.0;
    let average = hit * (1.0 - crit_chance) + crit * crit_chance;
    let duration = ctx.env.game_constants.base_flammability_duration;
    average * (hit_rate * duration - 1.0).max(0.0)
}

pub(in crate::calc::offense) fn threshold_ailment_chances(
    ctx: &AilmentEnv<'_>,
    pass: &HandResult,
    spec: &ThresholdAilment,
) -> (f64, f64) {
    let (cfg, ailment) = (&pass.cfg, spec.name);
    let fake_shock = ailment == "Shock" && is_fake_hit(cfg);
    if !ctx.is_hit
        || fake_shock
        || ctx.db.flag(&[&format!("Cannot{ailment}")], cfg)
        || ctx.enemy_threshold <= 0.0
    {
        return (0.0, 0.0);
    }
    let (hit_avg, crit_avg) = spec.average_damage(ctx.db, cfg, &pass.hits);
    let chance_mult = (spec.chance_multiplier)(&ctx.env.game_constants);
    let c_name = format!("Enemy{ailment}Chance");
    let e_name = format!("Self{ailment}Chance");
    let base = ctx.db.sum(ModType::Base, &[&c_name, "AilmentChance"], cfg)
        + ctx.env.enemy_db.sum(ModType::Base, &[&e_name], cfg);
    let inc = ctx.db.sum(ModType::Inc, &[&c_name, "AilmentChance"], cfg)
        + ctx.env.enemy_db.sum(ModType::Inc, &[&e_name], cfg);
    let more =
        ctx.db.more(&[&c_name, "AilmentChance"], cfg) * ctx.env.enemy_db.more(&[&e_name], cfg);
    let scale = (1.0 + inc / 100.0) * more;
    let calc = |avg: f64| (avg / ctx.enemy_threshold * chance_mult + base) * scale;
    let (hit, crit) = (calc(hit_avg), calc(crit_avg));
    let other = if ailment == "Ignite" {
        other_flammability(ctx, pass, (hit, crit))
    } else {
        0.0
    };
    (
        (hit + other).clamp(0.0, 100.0),
        (crit + other).clamp(0.0, 100.0),
    )
}
