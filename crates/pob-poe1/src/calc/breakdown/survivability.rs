//! Modifier sources and formula inputs for recovery.

use pob_core::BreakdownUnit::{Multiplier, Number, PerSecond, Percent};
use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

pub(in crate::calc) fn capture_regen(
    b: &mut StatBreakdown,
    db: &dyn ModStore,
    (pool, flat, percent, inc, more, recovery): (f64, f64, f64, f64, f64, f64),
) {
    let cfg = EvalConfig::default();
    let regen = b.stat_key.clone();
    let names = &[regen.as_str()];
    b.add_query(db, ModType::Base, names, &cfg);
    b.add_query(db, ModType::More, names, &cfg);
    if inc.total_cmp(&db.sum(ModType::Inc, names, &cfg)).is_eq() {
        b.add_query(db, ModType::Inc, names, &cfg);
    } else {
        b.add_entries(db, ModType::Inc, names, &cfg);
        b.inc_total = inc;
    }
    b.add_entries(db, ModType::Base, &[&format!("{regen}Percent")], &cfg);
    b.add_scaling_entries(db, &[&regen.replace("Regen", "RecoveryRate")], &cfg);
    b.add_regen_components(pool, flat, percent, inc, more);
    b.add_components(&[("Recovery rate factor", recovery, Multiplier)]);
}

pub(in crate::calc) fn capture_recharge(
    b: &mut StatBreakdown,
    db: &dyn ModStore,
    (pool, base, inc, more, recovery): (f64, f64, f64, f64, f64),
) {
    let cfg = EvalConfig::default();
    b.add_scale(db, &["EnergyShieldRecharge"], &cfg, true);
    b.add_entries(db, ModType::Override, &["EnergyShieldRecharge"], &cfg);
    b.add_scaling_entries(db, &[&b.stat_key.replace("Recharge", "RecoveryRate")], &cfg);
    b.add_components(&[
        ("Resource pool", pool, Number),
        ("Base recharge per second", base * 100.0, Percent),
        ("Increased recharge", inc, Percent),
        ("More recharge factor", more, Multiplier),
        ("Recovery rate factor", recovery, Multiplier),
    ]);
}

pub(in crate::calc) fn capture_no_regen(b: Option<&mut StatBreakdown>, reason: &str) {
    if let Some(b) = b {
        b.add_components(&[(reason, 0.0, PerSecond)]);
    }
}
