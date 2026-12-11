//! Enemy avoidance and config rules of the ailment chances (`CalcOffence.lua:4280-4345`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::setup::Env;

/// Share of the chance of an elemental ailment that the enemy does not avoid.
pub(super) fn elemental_share(env: &Env<'_>, ailment: &str) -> f64 {
    let cfg = EvalConfig::default();
    let immune = format!("{ailment}Immune");
    if env
        .enemy_db
        .flag(&[&immune, "ElementalAilmentImmune"], &cfg)
    {
        return 0.0;
    }
    let avoid = format!("Avoid{ailment}");
    let names = [&avoid, "AvoidAilments", "AvoidElementalAilments"];
    1.0 - env.enemy_db.sum(ModType::Base, &names, &cfg).min(100.0) / 100.0
}

/// Share of the final chance of an ailment that remains. Upstream applies the avoidance of the
/// ailment itself a second time.
pub(super) fn final_share(env: &Env<'_>, ailment: &str) -> f64 {
    let cfg = EvalConfig::default();
    if env.enemy_db.flag(&[&format!("{ailment}Immune")], &cfg) {
        return 0.0;
    }
    let avoid = format!("Avoid{ailment}");
    1.0 - env.enemy_db.sum(ModType::Base, &[&avoid], &cfg) / 100.0
}

/// Whether only critical strikes inflict ailments.
pub(super) fn only_from_crit(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> bool {
    env.config.text("ailmentMode") == Some("CRIT") || db.flag(&["AilmentsOnlyFromCrit"], cfg)
}
