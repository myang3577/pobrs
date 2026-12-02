//! Helpers over `ModStore` queries (`calcLib` in `Modules/CalcTools.lua`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

/// `calcLib.mod`: `(1 + INC / 100) * MORE`.
pub(super) fn modifier(db: &dyn ModStore, cfg: &EvalConfig, names: &[&str]) -> f64 {
    (1.0 + db.sum(ModType::Inc, names, cfg) / 100.0) * db.more(names, cfg)
}

/// `calcLib.val`: base value scaled by [`modifier`]. Zero when there is no base.
pub(super) fn value(db: &dyn ModStore, cfg: &EvalConfig, name: &str) -> f64 {
    let base = db.sum(ModType::Base, &[name], cfg);
    if base == 0.0 {
        0.0
    } else {
        base * modifier(db, cfg, &[name])
    }
}

/// Rounds half away from zero like the upstream `round`.
pub(super) fn round(value: f64) -> f64 {
    value.round()
}
