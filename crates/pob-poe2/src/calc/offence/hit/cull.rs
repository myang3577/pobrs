//! Culling Strike: the threshold of life under which the hits of the skill kill the enemy
//! (`CalcOffence.lua:4234-4265`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType, ModValue};

use crate::calc::breakdown::calcs::offence::average;
use crate::calc::setup::Env;

/// The cull of a skill: the threshold and the damage multiplier, and the parts of the threshold.
pub(in crate::calc::offence) struct Cull {
    /// Threshold in percent (`CullPercent`).
    pub percent: f64,
    /// Damage multiplier (`CullMultiplier`).
    pub mult: f64,
    pub parts: average::CullParts,
}

/// Computes culling multiplier from player skill and enemy rarity (`CalcOffence.lua:4234-4247`).
pub(in crate::calc::offence) fn cull_multiplier(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    crit_chance: f64,
    hit_rate: f64,
) -> Cull {
    let game = &env.game_constants;
    let (rarity, thresh) = if env.enemy_db.get_condition("Unique", cfg) {
        ("Unique", game.culling_strike_unique_threshold)
    } else if env.enemy_db.get_condition("RareOrUnique", cfg) {
        ("Rare", game.culling_strike_rare_threshold)
    } else {
        ("Normal", game.culling_strike_normal_threshold)
    };
    let (raw_crit_cull, crit_override) =
        cull_source(db, cfg, ("CriticalCullPercent", "CritCanCull"), thresh);
    let crit_cull = if raw_crit_cull > 0.0 {
        let scaled =
            raw_crit_cull * (1.0 - (1.0 - crit_chance / 100.0).clamp(0.0, 1.0).powf(hit_rate));
        raw_crit_cull.min(scaled)
    } else {
        0.0
    };
    let (reg_cull, reg_override) = cull_source(db, cfg, ("CullPercent", "CanCull"), thresh);
    let inc = 1.0 + db.sum(ModType::Inc, &["CullPercent"], cfg) / 100.0;
    let pct = crit_cull.max(reg_cull) * inc;
    let parts = average::CullParts {
        regular: (reg_cull, reg_override),
        critical: (crit_cull, crit_override),
        inc,
        rarity,
        total: pct,
    };
    let mult = if pct >= 100.0 || pct <= 0.0 {
        1.0
    } else {
        100.0 / (100.0 - pct)
    };
    Cull {
        percent: pct.max(0.0),
        mult,
        parts,
    }
}

/// A cull threshold: the override of `name`, or the threshold of the enemy when the skill has
/// `flag`. The flag tells whether a positive override sets it.
fn cull_source(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    (name, flag): (&str, &str),
    thresh: f64,
) -> (f64, bool) {
    match db.override_val(&[name], cfg) {
        Some(ModValue::Number(n)) => (n, n > 0.0),
        _ if db.flag(&[flag], cfg) => (thresh, false),
        _ => (0.0, false),
    }
}
