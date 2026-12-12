//! Resource recharge and its delay.

use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::ModStore;

use super::{cfg, inc_sum, more, round, store_flag};
use crate::calc::breakdown::calcs::defence::recovery as calcs;
use crate::calc::breakdown::survivability as breakdown;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// The `base` recharge delay shortened by the `faster` modifier. A modifier of -100% or less never
/// ends the delay, which is infinite and so not set.
pub(super) fn recharge_delay(db: &dyn ModStore, base: f64, faster: &str) -> f64 {
    let speed = 1.0 + inc_sum(db, faster) / 100.0;
    if speed <= 0.0 {
        return f64::INFINITY;
    }
    base / speed
}

pub(super) fn energy_shield_recharge(
    env: &Env<'_>,
    db: &dyn ModStore,
    out: &mut Poe1CalcOutput,
    breakdown: Option<&mut StatBreakdown>,
) {
    let to_life = store_flag(db, "EnergyShieldRechargeAppliesToLife")
        && !store_flag(db, "CannotRecoverLifeOutsideLeech");
    let to_es = !(store_flag(db, "NoEnergyShieldRecharge")
        || store_flag(db, "CannotGainEnergyShield")
        || to_life);
    out.set_flag("EnergyShieldRechargeAppliesToLife", to_life);
    out.set_flag("EnergyShieldRechargeAppliesToEnergyShield", to_es);
    if !(to_life || to_es) {
        out.set("EnergyShieldRecharge", 0.0);
        breakdown::capture_no_regen(breakdown, "Recharge disabled");
        return;
    }
    let inc = inc_sum(db, "EnergyShieldRecharge");
    let more = more(db, "EnergyShieldRecharge");
    let base = db
        .override_val(&["EnergyShieldRecharge"], &cfg())
        .and_then(|v| v.as_number())
        .unwrap_or(env.constants.misc.energy_shield_recharge_base);
    let (pool, key) = if to_life {
        (out.stat("Life"), "Life")
    } else {
        (out.stat("EnergyShield"), "EnergyShield")
    };
    let rate = out.stat(&format!("{key}RecoveryRateMod"));
    let stat = format!("{key}Recharge");
    if let Some(b) = breakdown.filter(|b| b.stat_key == stat) {
        breakdown::capture_recharge(b, db, (pool, base, inc, more, rate));
    }
    let recharge = pool * base * (1.0 + inc / 100.0) * more;
    out.set(&stat, round(recharge * rate));
    let base_delay = env.constants.misc.energy_shield_recharge_delay;
    let delay = recharge_delay(db, base_delay, "EnergyShieldRechargeFaster");
    out.set("EnergyShieldRechargeDelay", delay);
    if let Some(b) = out.breakdown() {
        let total = round(recharge * rate);
        calcs::recharge(b, key, (pool, base, inc, more), (rate, recharge, total));
        let faster = inc_sum(db, "EnergyShieldRechargeFaster");
        calcs::recharge_delay(b, "EnergyShieldRechargeDelay", (base_delay, faster, delay));
    }
}
