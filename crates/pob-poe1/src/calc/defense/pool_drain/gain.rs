//! Per-hit recovery (block, suppression, and Defiance of Destiny) and mitigation factors for
//! EHP pool drain (`CalcDefence.lua:2721-2770, 2822-2877`).

use pob_core::mod_db::{ModStore, ModType};

use super::PoolState;
use crate::calc::defense::cfg;
use crate::calc::defense::pools::PoolSpec;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Block, suppression, and extra avoidance factors for EHP calculation.
pub(in crate::calc::defense) struct EhpFactors {
    pub(in crate::calc::defense) block_chance: f64,
    pub(in crate::calc::defense) block_effect: f64,
    pub(in crate::calc::defense) raw_suppress: f64,
    pub(in crate::calc::defense) suppression_effect: f64,
    pub(in crate::calc::defense) extra_avoid: f64,
}

/// Computes block, spell suppression, and projectile avoidance factors for EHP.
pub(in crate::calc::defense) fn ehp_mitigation_factors(
    cat: &str,
    cannot_be_blocked: bool,
    out: &Poe1CalcOutput,
) -> EhpFactors {
    let block_chance = if cannot_be_blocked {
        0.0
    } else {
        match cat {
            "Melee" | "Untyped" => out.stat("EffectiveBlockChance") / 100.0,
            "Average" => out.stat("EffectiveAverageBlockChance") / 100.0,
            _ => out.stat(&format!("Effective{cat}BlockChance")) / 100.0,
        }
    };
    let block_effect = 1.0 - block_chance * (out.stat("BlockEffect") / 100.0);
    let raw_suppress = match cat {
        "Spell" | "SpellProjectile" | "Average" => {
            out.stat("EffectiveSpellSuppressionChance") / 100.0
        }
        _ => 0.0,
    };
    let suppression_effect = if raw_suppress < 1.0 {
        let suppress = if cat == "Average" {
            raw_suppress / 2.0
        } else {
            raw_suppress
        };
        1.0 - suppress * (out.stat("SpellSuppressionEffect") / 100.0)
    } else {
        1.0
    };
    let extra_avoid = match cat {
        "Projectile" | "SpellProjectile" => out.stat("AvoidProjectilesChance"),
        "Average" => out.stat("AvoidProjectilesChance") / 2.0,
        _ => 0.0,
    };
    EhpFactors {
        block_chance,
        block_effect,
        raw_suppress,
        suppression_effect,
        extra_avoid,
    }
}

/// Recovery triggered per hit (block, suppression, and Defiance of Destiny) during EHP drain.
#[derive(Clone, Copy, Default)]
pub(in crate::calc::defense) struct GainWhenHit {
    pub(in crate::calc::defense) active: bool,
    pub(in crate::calc::defense) life: f64,
    pub(in crate::calc::defense) mana: f64,
    pub(in crate::calc::defense) es: f64,
    pub(in crate::calc::defense) missing_life_pct: f64,
    pub(in crate::calc::defense) missing_mana_pct: f64,
}

impl GainWhenHit {
    /// Computes per-hit block/suppression/missing-pool recovery (`CalcDefence.lua:2834-2877`).
    pub(in crate::calc::defense) fn from_env(
        env: &Env<'_>,
        out: &Poe1CalcOutput,
        cat: &str,
        factors: &EhpFactors,
        num_damaging: f64,
    ) -> Self {
        if env.config.flag("DisableEHPGainOnBlock") || num_damaging <= 1.0 {
            return Self::default();
        }
        let mut life = out.stat("LifeOnBlock") * factors.block_chance;
        let mana = out.stat("ManaOnBlock") * factors.block_chance;
        let mut es = out.stat("EnergyShieldOnBlock") * factors.block_chance;
        if matches!(cat, "Spell" | "SpellProjectile") {
            es += out.stat("EnergyShieldOnSpellBlock") * factors.block_chance;
        } else if cat == "Average" {
            es += out.stat("EnergyShieldOnSpellBlock") / 2.0 * factors.block_chance;
        }
        let suppress_mult = if factors.raw_suppress < 1.0 {
            if cat == "Average" {
                factors.raw_suppress / 2.0
            } else {
                factors.raw_suppress
            }
        } else if cat == "Average" {
            0.5
        } else {
            1.0
        };
        es += out.stat("EnergyShieldOnSuppress") * suppress_mult;
        life += out.stat("LifeOnSuppress") * suppress_mult;
        let missing_life_pct = env
            .db
            .sum(ModType::Base, &["MissingLifeBeforeEnemyHit"], &cfg());
        let missing_mana_pct = env
            .db
            .sum(ModType::Base, &["MissingManaBeforeEnemyHit"], &cfg());
        let active = life != 0.0
            || mana != 0.0
            || es != 0.0
            || missing_life_pct != 0.0
            || missing_mana_pct != 0.0;
        Self {
            active,
            life,
            mana,
            es,
            missing_life_pct,
            missing_mana_pct,
        }
    }

    pub(super) fn for_speedup(self) -> Self {
        if self.active {
            Self {
                active: true,
                life: self.life,
                mana: self.mana,
                es: self.es,
                missing_life_pct: 0.0,
                missing_mana_pct: 0.0,
            }
        } else {
            Self::default()
        }
    }

    pub(super) fn apply_pre_hit(
        self,
        pool: &mut PoolState,
        spec: &PoolSpec,
        mult: f64,
        cycles: f64,
    ) {
        let has_any = self.active || self.missing_life_pct != 0.0 || self.missing_mana_pct != 0.0;
        if has_any && (mult > 1.0 || cycles > 1.0) {
            let gm = mult * cycles;
            if self.missing_life_pct != 0.0 {
                let add =
                    self.missing_life_pct * (spec.life_unreserved - pool.life) * (gm - 1.0) / 100.0;
                pool.life = (pool.life + add).min(gm * spec.life_recoverable);
            }
            if self.missing_mana_pct != 0.0 {
                let add =
                    self.missing_mana_pct * (spec.mana_unreserved - pool.mana) * (gm - 1.0) / 100.0;
                pool.mana = (pool.mana + add).min(gm * spec.mana_unreserved);
            }
            if self.active {
                pool.life = (pool.life + self.life * (gm - 1.0)).min(gm * spec.life_recoverable);
                pool.mana = (pool.mana + self.mana * (gm - 1.0)).min(gm * spec.mana_unreserved);
                pool.es = (pool.es + self.es * (gm - 1.0)).min(gm * spec.es_cap);
            }
        }
        if self.missing_life_pct != 0.0 && pool.life > 0.0 {
            let add = self.missing_life_pct * (spec.life_unreserved - pool.life) / 100.0;
            pool.life = (pool.life + add).min(spec.life_recoverable);
        }
        if self.missing_mana_pct != 0.0 && pool.mana > 0.0 {
            let add = self.missing_mana_pct * (spec.mana_unreserved - pool.mana) / 100.0;
            pool.mana = (pool.mana + add).min(spec.mana_unreserved);
        }
    }

    pub(super) fn apply_post_hit(self, pool: &mut PoolState, spec: &PoolSpec) {
        if self.active && pool.life > 0.0 {
            pool.life = (pool.life + self.life).min(spec.life_recoverable);
            pool.mana = (pool.mana + self.mana).min(spec.mana_unreserved);
            pool.es = (pool.es + self.es).min(spec.es_cap);
        }
    }
}
