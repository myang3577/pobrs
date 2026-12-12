//! The hit of the enemy in player versus player combat, when the build has the `PvpScaling`
//! input (`CalcDefence.lua:3552-3596`).

use super::super::number;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

/// Sets `PvPTotalTakenHit`: the hit of the enemy each `enemySkillTime` seconds after the scaling,
/// with the multiplier of the `enemyMultiplierPvpDamage` input.
pub(in crate::calc::ehp) fn record_taken(env: &Env, out: &mut CalcOutput) {
    if env.config.flag("PvpScaling") != Some(true) {
        return;
    }
    let time = number(out, "enemySkillTime");
    let multiplier = env
        .config
        .number("enemyMultiplierPvpDamage")
        .unwrap_or(100.0)
        / 100.0;
    let taken = number(out, "totalTakenHit");
    let non_elemental = (number(out, "PhysicalTakenHit") + number(out, "ChaosTakenHit")) / taken;
    let scaling = env.misc.pvp.scaling();
    let hit = scaling.hit(taken, time, non_elemental, multiplier);
    out.set("PvPTotalTakenHit", hit.total);
    if let Some(b) = out.breakdown() {
        b.set("PvPTotalTakenHit", scaling.breakdown(&hit, hit.total));
    }
}
