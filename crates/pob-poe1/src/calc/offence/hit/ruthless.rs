//! Ruthless blows (`CalcOffence.lua`, "Calculate Ruthless Blow chance/multipliers").

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::modlib::round;
use crate::calc::setup::Env;

/// How often ruthless blows occur and how much damage they deal.
pub(in crate::calc::offence) struct RuthlessBlows {
    pub(in crate::calc::offence) max_count: f64,
    /// Chance of a ruthless blow, in percent.
    pub(in crate::calc::offence) chance: f64,
    pub(in crate::calc::offence) hit_multiplier: f64,
    pub(in crate::calc::offence) ailment_multiplier: f64,
}

/// True when the config shows only the ruthless blows.
fn shows_maximum(env: &Env<'_>) -> bool {
    env.config.text("ruthlessSupportMode") == Some("MAX")
}

impl RuthlessBlows {
    pub(in crate::calc::offence) fn new(
        env: &Env<'_>,
        db: &dyn ModStore,
        cfg: &EvalConfig,
    ) -> Self {
        let sum = |name: &str| db.sum(ModType::Base, &[name], cfg);
        let max_count = sum("RuthlessBlowMaxCount");
        let chance =
            if !env.mode.combat() || max_count <= 0.0 || db.get_condition("usedByMirage", cfg) {
                0.0
            } else if shows_maximum(env) {
                100.0
            } else {
                round(100.0 / max_count)
            };
        Self {
            max_count,
            chance,
            hit_multiplier: 1.0 + sum("RuthlessBlowHitMultiplier") / 100.0,
            ailment_multiplier: 1.0 + sum("RuthlessBlowAilmentMultiplier") / 100.0,
        }
    }

    fn effect(&self, multiplier: f64) -> f64 {
        let chance = self.chance / 100.0;
        1.0 - chance + chance * multiplier
    }

    /// Average multiplier of hit damage.
    pub(in crate::calc::offence) fn hit_effect(&self) -> f64 {
        self.effect(self.hit_multiplier)
    }

    /// Average multiplier of ailment damage.
    pub(in crate::calc::offence) fn ailment_effect(&self) -> f64 {
        self.effect(self.ailment_multiplier)
    }

    /// Share of the hits that the DPS counts: only the ruthless blows, if the config shows them.
    pub(in crate::calc::offence) fn dps_share(&self, env: &Env<'_>) -> f64 {
        if self.chance > 0.0 && shows_maximum(env) {
            1.0 / self.max_count
        } else {
            1.0
        }
    }
}
