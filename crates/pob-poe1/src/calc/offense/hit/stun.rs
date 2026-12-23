//! The stun threshold and the stun duration of the enemy (`CalcOffence.lua:5577-5645`), and the
//! knockback distance.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::breakdown::calcs::offense::skill_stats;
use crate::calc::breakdown::calcs::offense::stun::{self, StunSteps};
use crate::calc::modlib::skill_data_num;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Stun threshold and stun duration of the enemy.
pub(super) fn enemy_stun(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let stun_red = -db.sum(ModType::Inc, &["EnemyStunThreshold"], cfg);
    let thresh_mod = if stun_red > 75.0 {
        1.0 - (75.0 + (stun_red - 75.0) * 25.0 / (stun_red - 50.0)) / 100.0
    } else {
        1.0 - stun_red / 100.0
    };
    out.set("EnemyStunThresholdMod", thresh_mod);
    let steps = stun_steps(env, db, cfg, out.stat("CritChance"));
    out.set("EnemyStunDuration", steps.duration.0);
}

/// `breakdown.EnemyStunDuration` and `breakdown.KnockbackDistance` of a pass.
pub(in crate::calc::offense) fn record_stun(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let steps = stun_steps(env, db, cfg, out.stat("CritChance"));
    let knockback = out
        .stats
        .get("KnockbackDistance")
        .copied()
        .filter(|_| out.stat("KnockbackChance") > 0.0);
    let action_speed = crate::calc::defense::derived_keys::action_speed_mod(env);
    let Some(b) = out.breakdown() else {
        return;
    };
    if let Some(distance) = knockback {
        skill_stats::radius_only(b, "KnockbackDistance", distance);
    }
    stun::enemy_stun(b, &steps, action_speed);
}

/// The steps of the stun duration of the enemy.
fn stun_steps(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig, crit_chance: f64) -> StunSteps {
    let cc = crit_chance / 100.0;
    let base_stun = skill_data_num(db, cfg, "baseStunDuration")
        .unwrap_or(env.constants.misc.stun_base_duration);
    let inc_dur = db.sum(ModType::Inc, &["EnemyStunDuration"], cfg);
    let inc_crit = db.sum(ModType::Inc, &["EnemyStunDurationOnCrit"], cfg);
    let more_dur = db.more(&["EnemyStunDuration"], cfg);
    let dbl_chance = (db.sum(ModType::Base, &["DoubleEnemyStunDurationChance"], cfg)
        + env
            .enemy_db
            .sum(ModType::Base, &["SelfDoubleStunDurationChance"], cfg))
    .min(100.0);
    let inc_recov = env.enemy_db.sum(ModType::Inc, &["StunRecovery"], cfg);
    let mut stun_dur = base_stun * more_dur / (1.0 + inc_recov / 100.0);
    stun_dur *= 1.0 + (inc_dur + inc_crit * cc) / 100.0;
    if dbl_chance != 0.0 {
        stun_dur *= 1.0 + dbl_chance / 100.0;
    }
    let mut steps = StunSteps {
        base: base_stun,
        inc: inc_dur,
        inc_crit,
        more: more_dur,
        double: dbl_chance,
        recovery: inc_recov,
        crit_chance,
        duration: (stun_dur, stun_dur, stun_dur),
    };
    let (min, max) = steps.range();
    steps.duration = (stun_dur, min, max);
    steps
}
