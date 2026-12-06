//! Modifier sources and formula inputs for recovery.

use pob_core::BreakdownUnit::{Multiplier, Number, PerSecond, Percent};
use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::{output::CalcOutput, setup::Env};

pub(in crate::calc) fn capture_recovery(b: &mut StatBreakdown, env: &Env, out: &CalcOutput) {
    if out.number(&b.stat_key).is_none() {
        return;
    }
    let key = b.stat_key.clone();
    match key.as_str() {
        "LifeRegen" | "ManaRegen" | "EnergyShieldRegen" => {
            capture_regen(b, env, out, key.trim_end_matches("Regen"));
        }
        "LifeRecharge" | "EnergyShieldRecharge" => {
            capture_recharge(b, env, out, key.trim_end_matches("Recharge"));
        }
        _ => {}
    }
}

fn capture_regen(b: &mut StatBreakdown, env: &Env, out: &CalcOutput, resource: &str) {
    let cfg = EvalConfig::default();
    let db = &env.db;
    if db.flag(
        &[
            &format!("No{resource}Regen"),
            &format!("CannotGain{resource}"),
        ],
        &cfg,
    ) {
        b.add_components(&[("Regeneration disabled", 0.0, PerSecond)]);
        return;
    }
    let name = format!("{resource}Regen");
    let percent = format!("{name}Percent");
    let names = &[name.as_str(), &format!("{resource}RecoveryRate")];
    b.add_query(db, ModType::Base, &[&name], &cfg);
    b.add_entries(db, ModType::Base, &[&percent], &cfg);
    b.add_scale(db, names, &cfg, true);
    b.add_regen_components(
        out.number(resource).unwrap_or_default(),
        b.base_total,
        db.sum(ModType::Base, &[&percent], &cfg),
        b.inc_total,
        b.more_mult,
    );
}

fn capture_recharge(b: &mut StatBreakdown, env: &Env, out: &CalcOutput, resource: &str) {
    if out.flag("EnergyShieldRechargeAppliesToEnergyShield") == Some(false)
        && out.flag("EnergyShieldRechargeAppliesToLife") != Some(true)
    {
        b.add_components(&[("Recharge disabled", 0.0, PerSecond)]);
        return;
    }
    let cfg = EvalConfig::default();
    b.add_scale(&env.db, &["EnergyShieldRecharge"], &cfg, true);
    let rate_name = format!("{resource}RecoveryRate");
    b.add_scaling_entries(&env.db, &[&rate_name], &cfg);
    let pool = out.number(resource).unwrap_or_default();
    let base = env.misc(
        "EnergyShieldRechargeBase",
        crate::calc::ehp::ES_RECHARGE_BASE,
    );
    b.add_components(&[
        ("Resource pool", pool, Number),
        ("Base recharge per second", base * 100.0, Percent),
        ("Increased recharge", b.inc_total, Percent),
        ("More recharge factor", b.more_mult, Multiplier),
    ]);
    b.add_stat_components(
        |key| out.number(key),
        &[(
            &format!("{rate_name}Mod"),
            "Recovery rate factor",
            Multiplier,
        )],
    );
}
