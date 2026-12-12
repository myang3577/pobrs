//! Reservation of life and mana by skills (`CalcPerform.lua:2090-2180`).

use std::collections::BTreeSet;

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType, ModValue};

use super::decode_aura_entry;
use super::gems::GemEffect;
use super::gems::buff_effect::SkillBuffSetup;
use crate::calc::modlib::{round, skill_data_flag, skill_data_num, support_cost_multiplier};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use crate::mod_parser::wrap_aura_mod;

/// Reservation of one pool in percent and flat units, before it is applied to the pool.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct Reserved {
    pub(in crate::calc) flat: f64,
    pub(in crate::calc) percent: f64,
    /// Part of `percent` from skills with `HasUncancellableReservation`.
    pub(super) uncancellable_percent: f64,
}

/// Mana and life that one skill reserves.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct SkillReservation {
    /// Shares of the pools in percent, rounded down, for the modifiers of the skill.
    pub(in crate::calc) percents: [f64; 2],
    /// The reservation before it is applied to the pools.
    pub(in crate::calc) reserved: [Reserved; 2],
}

/// The sum of two reservations of mana and life.
pub(super) fn add_reserved(total: [Reserved; 2], add: &[Reserved; 2]) -> [Reserved; 2] {
    std::array::from_fn(|pool| Reserved {
        flat: total[pool].flat + add[pool].flat,
        percent: total[pool].percent + add[pool].percent,
        uncancellable_percent: total[pool].uncancellable_percent + add[pool].uncancellable_percent,
    })
}

/// Modifiers of the reservation of one pool by one skill, and its base values.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct ReservationTerms {
    pub(in crate::calc) base_flat: f64,
    pub(in crate::calc) base_percent: f64,
    /// Support multiplier (`SupportManaMultiplier`).
    pub(in crate::calc) mult: f64,
    resource_more: f64,
    generic_more: f64,
    pub(in crate::calc) inc: f64,
    pub(in crate::calc) efficiency: f64,
    pub(in crate::calc) efficiency_more: f64,
}

impl ReservationTerms {
    fn read(skill_db: &dyn ModStore, cfg: &EvalConfig, pool: &str, base: Reserved) -> Self {
        let names = [format!("{pool}Reserved"), "Reserved".to_owned()];
        let reserved = [names[0].as_str(), names[1].as_str()];
        let eff_names = [
            format!("{pool}ReservationEfficiency"),
            "ReservationEfficiency".to_owned(),
        ];
        let eff = [eff_names[0].as_str(), eff_names[1].as_str()];
        Self {
            base_flat: base.flat,
            base_percent: base.percent,
            mult: support_cost_multiplier(skill_db.more(&["SupportManaMultiplier"], cfg)),
            resource_more: skill_db.more(&reserved[..1], cfg),
            generic_more: skill_db.more(&reserved[1..], cfg),
            inc: skill_db.sum(ModType::Inc, &reserved, cfg),
            efficiency: skill_db.sum(ModType::Inc, &eff, cfg).max(-100.0),
            efficiency_more: skill_db.more(&eff, cfg),
        }
    }

    /// The more modifier of both reservation names.
    pub(in crate::calc) fn more(&self) -> f64 {
        self.resource_more * self.generic_more
    }

    fn reserve(&self, base: f64) -> f64 {
        let start = (base * self.mult).trunc();
        if start == 0.0 {
            return 0.0;
        }
        let mut value = start + (start * self.inc / 100.0).trunc();
        value += (value * (self.resource_more - 1.0)).trunc();
        value += (value * (self.generic_more - 1.0)).trunc();
        if value <= 0.0 || self.efficiency <= -100.0 || self.efficiency_more <= 0.0 {
            return 0.0;
        }
        round(value / (1.0 + self.efficiency / 100.0) / self.efficiency_more).max(0.0)
    }
}

/// The reservation of mana and life by one skill, and the terms of each.
pub(in crate::calc) type SkillReserved = ([Reserved; 2], [ReservationTerms; 2]);

fn reservation(
    gem: &GemEffect<'_>,
    types: &BTreeSet<String>,
    skill_db: &dyn ModStore,
    cfg: &EvalConfig,
) -> SkillReserved {
    let Some(level) = gem.level_def() else {
        return Default::default();
    };
    if types.contains("ReservationBecomesCost") || types.contains("ZeroReservation") {
        return Default::default();
    }
    // `SkillData` overrides the gem level, even with 0 (Eternal Blessing).
    let get = |key: &str| {
        skill_data_num(skill_db, cfg, key)
            .or_else(|| level.reservation.get(key).copied())
            .unwrap_or(0.0)
    };
    let blood_magic = skill_db.flag(&["BloodMagicReserved"], cfg)
        && !skill_data_flag(skill_db, cfg, "requiresManaReservation");
    let mut mana = Reserved {
        flat: get("manaReservationFlat"),
        percent: get("manaReservationPercent"),
        ..Reserved::default()
    };
    let mut mana_forced = (
        skill_data_num(skill_db, cfg, "ManaReservationFlatForced"),
        skill_data_num(skill_db, cfg, "ManaReservationPercentForced"),
    );
    if skill_db.flag(&["ManaCostGainAsReservation"], cfg) && !level.cost.is_empty() {
        mana.flat = skill_db.sum(ModType::Base, &["ManaCostBase"], cfg)
            + level.cost.get("Mana").copied().unwrap_or(0.0);
    }
    let mut life = Reserved {
        flat: get("lifeReservationFlat"),
        percent: get("lifeReservationPercent"),
        ..Reserved::default()
    };
    let mut life_forced = (
        skill_data_num(skill_db, cfg, "LifeReservationFlatForced"),
        skill_data_num(skill_db, cfg, "LifeReservationPercentForced"),
    );
    if skill_db.flag(&["LifeCostGainAsReservation"], cfg) && !level.cost.is_empty() {
        life.flat = skill_db.sum(ModType::Base, &["LifeCostBase"], cfg)
            + level.cost.get("Life").copied().unwrap_or(0.0);
    }
    if blood_magic {
        life.flat += mana.flat;
        life.percent += mana.percent;
        mana = Reserved::default();
        life_forced = mana_forced;
        mana_forced = (None, None);
    }
    let mine_mult = types
        .contains("RemoteMined")
        .then_some(gem.skill_mine_count)
        .flatten()
        .map(f64::from);
    let stages = match gem.skill.name.as_str() {
        "Blood Sacrament" => blood_sacrament_stages(gem, skill_db, cfg),
        _ => 1.0,
    };
    let uncancellable = skill_db.flag(&["HasUncancellableReservation"], cfg);
    let calc = |r: Reserved, forced: (Option<f64>, Option<f64>), pool: &str| {
        let terms = ReservationTerms::read(skill_db, cfg, pool, r);
        let mut flat = forced.0.unwrap_or_else(|| terms.reserve(r.flat));
        let mut percent = forced
            .1
            .unwrap_or_else(|| terms.reserve(r.percent * 100.0) / 100.0);
        let scale = mine_mult.unwrap_or(1.0) * stages;
        flat *= scale;
        percent *= scale;
        let reserved = Reserved {
            flat,
            percent,
            uncancellable_percent: if uncancellable { percent } else { 0.0 },
        };
        (reserved, terms)
    };
    let (mana, mana_terms) = calc(mana, mana_forced, "Mana");
    let (life, life_terms) = calc(life, life_forced, "Life");
    ([mana, life], [mana_terms, life_terms])
}

/// Stages that Blood Sacrament reserves for.
fn blood_sacrament_stages(gem: &GemEffect<'_>, skill_db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let sum = |name: &str| skill_db.sum(ModType::Base, &[name], cfg);
    let limit = sum("Multiplier:BloodSacramentMaxStages");
    let chosen = gem.skill_stage_count.map_or(limit, f64::from);
    chosen.max(1.0 + sum("Multiplier:BloodSacramentMinimumStage"))
}

/// Reservation of the active skill of `setup`.
pub(super) fn skill_reservation(
    setup: &SkillBuffSetup<'_>,
    types: &BTreeSet<String>,
    cfg: &EvalConfig,
) -> SkillReserved {
    let has_stat = |k: &str| setup.stats.get(k).copied().unwrap_or(0.0) != 0.0;
    if has_stat("base_skill_no_reservation") || has_stat("aura_skill_no_reservation") {
        return Default::default();
    }
    reservation(&setup.active, types, &setup.skill_db, cfg)
}

/// Shares of mana and life in percent that a skill reserves (`ModStore:GetStat`): floored, capped
/// at 100, and 0 for an empty pool.
pub(super) fn reserved_percents(reserved: [Reserved; 2], max_pools: [f64; 2]) -> [f64; 2] {
    std::array::from_fn(|index| {
        let (reserved, pool) = (reserved[index], max_pools[index]);
        if pool <= 0.0 {
            return 0.0;
        }
        let amount = reserved.flat + (pool * reserved.percent / 100.0).ceil();
        (amount / pool * 100.0).floor().min(100.0)
    })
}

/// Sets the reservation that modifiers of the skill read.
pub(in crate::calc) fn set_reserved_stats(skill_db: &mut ModDB<'_>, percents: [f64; 2]) {
    for (stat, percent) in ["ManaReservedPercent", "LifeReservedPercent"]
        .into_iter()
        .zip(percents)
    {
        if percent > 0.0 {
            skill_db.state.set_stat(stat, percent);
        }
    }
}

pub(in crate::calc) fn output_reservation(
    env: &mut Env<'_>,
    totals: [Reserved; 2],
    out: &mut Poe1CalcOutput,
) {
    let cfg = EvalConfig::default();
    for (pool, total) in ["Mana", "Life"].into_iter().zip(totals) {
        let max = out.stat(pool);
        if max <= 0.0 {
            continue;
        }
        let extra = if pool == "Life" {
            env.db.sum(ModType::Base, &["ExtraLifeReserved"], &cfg)
        } else {
            0.0
        };
        let reserved = total.flat + (max * (total.percent + extra) / 100.0).ceil();
        let uncancellable = total.uncancellable_percent
            + env
                .db
                .sum(ModType::Base, &[&format!("Extra{pool}Reserved")], &cfg);
        let capped_reserved = reserved.min(max);
        out.set(&format!("{pool}Reserved"), capped_reserved);
        env.db
            .state
            .set_stat(&format!("{pool}Reserved"), capped_reserved);
        out.set(
            &format!("{pool}UncancellableReservation"),
            uncancellable.min(0.0),
        );
        out.set(
            &format!("{pool}CancellableReservation"),
            100.0 - uncancellable,
        );
        out.set(
            &format!("{pool}ReservedPercent"),
            (reserved / max * 100.0).min(100.0),
        );
        let unreserved = max - reserved;
        out.set(&format!("{pool}Unreserved"), unreserved);
        env.db.state.set_stat(
            &format!("{pool}Unreserved"),
            stat_of_unreserved(pool, max, unreserved),
        );
        out.set(
            &format!("{pool}UnreservedPercent"),
            unreserved / max * 100.0,
        );
        if unreserved / max <= low_pool_threshold(env, pool, &cfg) {
            env.db.state.set_condition(&format!("Low{pool}"), true);
        }
    }
}

/// The unreserved `pool` that modifiers read. Modifiers read negative unreserved mana as 0, and
/// an undefined one as all the mana (`ModStore:GetStat`).
fn stat_of_unreserved(pool: &str, max: f64, unreserved: f64) -> f64 {
    match pool {
        "Mana" if unreserved.is_nan() => max,
        "Mana" => unreserved.max(0.0),
        _ => unreserved,
    }
}

/// Fraction of the pool at or below which `Low<pool>` holds (`CalcPerform.lua:584`).
fn low_pool_threshold(env: &Env<'_>, pool: &str, cfg: &EvalConfig) -> f64 {
    let low = env
        .db
        .sum(ModType::Base, &[&format!("Low{pool}Percentage")], cfg);
    if low > 0.0 {
        return low;
    }
    env.constants.misc.low_pool_threshold
}

/// Turns the reserved mana and life into auras (`GrantReserved<pool>AsAura`).
pub(super) fn grant_reserved_auras(env: &mut Env<'_>, out: &Poe1CalcOutput) {
    for pool in ["Mana", "Life"] {
        let reserved = out.stat(&format!("{pool}Reserved"));
        let name = format!("GrantReserved{pool}AsAura");
        for value in env.db.list(&[name.as_str()], &EvalConfig::default()) {
            let Some((mut aura, _, _)) = decode_aura_entry(&value) else {
                continue;
            };
            let Some(share) = aura.value.as_number() else {
                continue;
            };
            aura.value = ModValue::Number((share * reserved).floor());
            env.db
                .add_mod(wrap_aura_mod(aura, "ExtraAura", false, Vec::new()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_amount_rounds_up_before_its_percentage() {
        let mana = Reserved {
            percent: 34.95,
            ..Reserved::default()
        };
        // 34.95% of 20 mana is 7 mana, which is 35%.
        let [percent, _] = reserved_percents([mana, Reserved::default()], [20.0, 0.0]);
        assert!((percent - 35.0).abs() < 1e-9);
    }
}
