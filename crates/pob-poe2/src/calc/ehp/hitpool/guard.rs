//! The shared Guard pool before Life and Energy Shield.

use pob_core::breakdown::lua_format::d;

use super::{PERCENT_CAP, breakdown, flag, max_of, number, sum};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

pub(super) fn calculate_shared(env: &Env, out: &mut CalcOutput) {
    let rate = sum(env, "GuardAbsorbRate").min(PERCENT_CAP);
    out.set("sharedGuardAbsorbRate", rate);
    if rate <= 0.0 {
        return;
    }
    let (pool, label) = if flag(env, "GuardMaximumBasedOnEnergyShield") {
        ("EnergyShield", "energy shield")
    } else {
        ("Life", "life")
    };
    let cap = 2.0 * number(out, pool);
    let limit = max_of(env, "GuardAbsorbLimit");
    let guard = limit.min(cap);
    out.set("sharedGuardAbsorb", guard);
    out.set_flag("OnlySharedGuard", true);
    if let Some(b) = out.breakdown() {
        if rate >= PERCENT_CAP {
            b.set(
                "sharedGuardAbsorb",
                vec![
                    format!("{} ^8(guard)", d(limit)),
                    format!("{} ^8(maximum guard: 200% of maximum {label})", d(cap)),
                    format!("= {}", d(guard)),
                ],
            );
        } else {
            breakdown::absorb(b, "sharedGuardAbsorb", "guard", (guard, rate));
        }
    }
}
