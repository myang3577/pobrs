//! Resource recharge and its delay.

use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::ModStore;

use super::{cfg, inc_sum, misc_const, more, round, store_flag};
use crate::calc::breakdown::survivability as breakdown;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const RECHARGE_DELAY: f64 = 2.0;
const ES_RECHARGE_BASE: f64 = 2000.0 / 60.0 / 100.0;

/// Recharge delay shortened by the `faster` modifier. A modifier of -100% or less never ends the
/// delay, which is infinite and so not set.
pub(super) fn recharge_delay(
    env: &Env<'_>,
    db: &dyn ModStore,
    constant: &str,
    faster: &str,
) -> f64 {
    let speed = 1.0 + inc_sum(db, faster) / 100.0;
    if speed <= 0.0 {
        return f64::INFINITY;
    }
    misc_const(env, constant, RECHARGE_DELAY) / speed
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
        .unwrap_or_else(|| misc_const(env, "EnergyShieldRechargeBase", ES_RECHARGE_BASE));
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
    let delay = recharge_delay(
        env,
        db,
        "EnergyShieldRechargeDelay",
        "EnergyShieldRechargeFaster",
    );
    out.set("EnergyShieldRechargeDelay", delay);
}
