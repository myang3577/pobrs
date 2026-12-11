//! Chances to deal double and triple damage (`CalcOffence.lua:4195-4216`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::setup::Env;

/// Double and triple damage of a hand pass. Chances are in percent, and effects are fractions.
pub(in crate::calc::offence) struct DamageEffects {
    pub triple_chance_on_crit: f64,
    pub triple_chance: f64,
    pub triple_effect: f64,
    pub double_chance_on_crit: f64,
    pub double_chance: f64,
    pub double_effect: f64,
    /// Average multiplier of the damage of a hit.
    pub scaled: f64,
}

pub(in crate::calc::offence) fn damage_effects(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    crit_chance: f64,
) -> DamageEffects {
    let base = |name: &str| db.sum(ModType::Base, &[name], cfg);
    let triple_chance_on_crit = base("TripleDamageChanceOnCrit").min(100.0);
    // Upstream does not add the chance on a critical hit and the one that the enemy gives.
    let triple_chance = base("TripleDamageChance").min(100.0);
    let triple_effect = 2.0 * triple_chance / 100.0;
    let double_chance_on_crit = base("DoubleDamageChanceOnCrit").min(100.0);
    let from_enemy = if env.mode.effective() {
        env.enemy_db
            .sum(ModType::Base, &["SelfDoubleDamageChance"], cfg)
    } else {
        0.0
    };
    let any_double_chance =
        (base("DoubleDamageChance") + from_enemy + double_chance_on_crit * crit_chance / 100.0)
            .min(100.0);
    // Triple damage replaces double damage.
    let double_chance = (any_double_chance * (1.0 - triple_chance / 100.0)).max(0.0);
    let double_effect = double_chance / 100.0;
    DamageEffects {
        triple_chance_on_crit,
        triple_chance,
        triple_effect,
        double_chance_on_crit,
        double_chance,
        double_effect,
        scaled: 1.0 + double_effect + triple_effect,
    }
}
