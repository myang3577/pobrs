//! Reservation of life and mana by skills (`CalcPerform.lua:2090-2180`).

use std::collections::BTreeSet;

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

use super::gems::GemEffect;
use super::gems::buff_effect::SkillBuffSetup;
use crate::calc::modlib::{round, skill_data_flag, skill_data_num, support_cost_multiplier};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Reservation of one pool in percent and flat units, before it is applied to the pool.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct Reserved {
    pub(super) flat: f64,
    pub(super) percent: f64,
    /// Part of `percent` from skills with `HasUncancellableReservation`.
    pub(super) uncancellable_percent: f64,
}

/// The sum of two reservations of mana and life.
pub(super) fn add_reserved(total: [Reserved; 2], add: &[Reserved; 2]) -> [Reserved; 2] {
    std::array::from_fn(|pool| Reserved {
        flat: total[pool].flat + add[pool].flat,
        percent: total[pool].percent + add[pool].percent,
        uncancellable_percent: total[pool].uncancellable_percent + add[pool].uncancellable_percent,
    })
}

fn reserve_one(
    base: f64,
    scale: f64,
    skill_db: &dyn ModStore,
    cfg: &EvalConfig,
    pool: &str,
) -> f64 {
    let names = [format!("{pool}Reserved"), "Reserved".to_owned()];
    let reserved = [names[0].as_str(), names[1].as_str()];
    let eff_names = [
        format!("{pool}ReservationEfficiency"),
        "ReservationEfficiency".to_owned(),
    ];
    let eff = [eff_names[0].as_str(), eff_names[1].as_str()];
    let resource_more = skill_db.more(&reserved[..1], cfg);
    let generic_more = skill_db.more(&reserved[1..], cfg);
    let inc = skill_db.sum(ModType::Inc, &reserved, cfg);
    let efficiency = skill_db.sum(ModType::Inc, &eff, cfg).max(-100.0);
    let efficiency_more = skill_db.more(&eff, cfg);
    let start = (base * scale).trunc();
    if start == 0.0 {
        return 0.0;
    }
    let mut value = start + (start * inc / 100.0).trunc();
    value += (value * (resource_more - 1.0)).trunc();
    value += (value * (generic_more - 1.0)).trunc();
    if value <= 0.0 || efficiency <= -100.0 || efficiency_more <= 0.0 {
        return 0.0;
    }
    round(value / (1.0 + efficiency / 100.0) / efficiency_more).max(0.0)
}

fn reservation(
    gem: &GemEffect<'_>,
    types: &BTreeSet<String>,
    skill_db: &dyn ModStore,
    cfg: &EvalConfig,
) -> [Reserved; 2] {
    let Some(level) = gem.level_def() else {
        return [Reserved::default(); 2];
    };
    if types.contains("ReservationBecomesCost") || types.contains("ZeroReservation") {
        return [Reserved::default(); 2];
    }
    let multiplier = support_cost_multiplier(skill_db.more(&["SupportManaMultiplier"], cfg));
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
    let uncancellable = skill_db.flag(&["HasUncancellableReservation"], cfg);
    let calc = |r: Reserved, forced: (Option<f64>, Option<f64>), pool: &str| {
        let mut flat = forced
            .0
            .unwrap_or_else(|| reserve_one(r.flat, multiplier, skill_db, cfg, pool));
        let mut percent = forced.1.unwrap_or_else(|| {
            reserve_one(r.percent * 100.0, multiplier, skill_db, cfg, pool) / 100.0
        });
        if let Some(mines) = mine_mult {
            flat *= mines;
            percent *= mines;
        }
        Reserved {
            flat,
            percent,
            uncancellable_percent: if uncancellable { percent } else { 0.0 },
        }
    };
    [
        calc(mana, mana_forced, "Mana"),
        calc(life, life_forced, "Life"),
    ]
}

/// Reservation of the active skill of `setup`.
pub(super) fn skill_reservation(
    setup: &SkillBuffSetup<'_>,
    types: &BTreeSet<String>,
    cfg: &EvalConfig,
) -> [Reserved; 2] {
    let has_stat = |k: &str| setup.stats.get(k).copied().unwrap_or(0.0) != 0.0;
    if has_stat("base_skill_no_reservation") || has_stat("aura_skill_no_reservation") {
        return [Reserved::default(); 2];
    }
    reservation(&setup.active, types, &setup.skill_db, cfg)
}

/// Sets the reservation that modifiers of the skill read (`ModStore:GetStat`): floored, capped
/// at 100, and 0 for an empty pool.
pub(super) fn set_reserved_stats(
    skill_db: &mut ModDB<'_>,
    reserved: [Reserved; 2],
    max_pools: [f64; 2],
) {
    for (idx, stat) in ["ManaReservedPercent", "LifeReservedPercent"]
        .into_iter()
        .enumerate()
    {
        let pool = max_pools[idx];
        let pct = if pool > 0.0 {
            let amount = reserved[idx].flat + (pool * reserved[idx].percent / 100.0).ceil();
            (amount / pool * 100.0).floor().min(100.0)
        } else {
            0.0
        };
        if pct > 0.0 {
            skill_db.state.set_stat(stat, pct);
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
        env.db
            .state
            .set_stat(&format!("{pool}Unreserved"), unreserved);
        out.set(
            &format!("{pool}UnreservedPercent"),
            unreserved / max * 100.0,
        );
        if unreserved / max <= low_pool_threshold(env, pool, &cfg) {
            env.db.state.set_condition(&format!("Low{pool}"), true);
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_amount_rounds_up_before_its_percentage() {
        let mut db = ModDB::default();
        let mana = Reserved {
            percent: 34.95,
            ..Reserved::default()
        };
        // 34.95% of 20 mana is 7 mana, which is 35%.
        set_reserved_stats(&mut db, [mana, Reserved::default()], [20.0, 0.0]);
        let reserved = db.state.stats.get("ManaReservedPercent");
        assert!(reserved.is_some_and(|value| (value - 35.0).abs() < 1e-9));
    }
}
