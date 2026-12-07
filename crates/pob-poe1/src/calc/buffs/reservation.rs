//! Reservation of life and mana by skills (`CalcPerform.lua:2090-2180`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

use super::gems::GemEffect;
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

pub(super) fn reservation(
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

pub(in crate::calc) fn compute_skill_reservation(
    skill_db: &mut ModDB<'_>,
    active: &GemEffect<'_>,
    effective_types: &BTreeSet<String>,
    cfg: &EvalConfig,
    stats: &BTreeMap<String, f64>,
    max_pools: [f64; 2],
) -> [Reserved; 2] {
    let has_stat = |k: &str| stats.get(k).copied().unwrap_or(0.0) != 0.0;
    let no_res_stat =
        has_stat("base_skill_no_reservation") || has_stat("aura_skill_no_reservation");
    let skill_reserved = if effective_types.contains("HasReservation") && !no_res_stat {
        reservation(active, effective_types, skill_db, cfg)
    } else {
        [Reserved::default(); 2]
    };
    // `ModStore:GetStat`: floored, capped at 100, and 0 for an empty pool.
    for (idx, stat) in ["ManaReservedPercent", "LifeReservedPercent"]
        .into_iter()
        .enumerate()
    {
        let pool = max_pools[idx];
        let pct = if pool > 0.0 {
            (skill_reserved[idx].percent + skill_reserved[idx].flat / pool * 100.0)
                .floor()
                .min(100.0)
        } else {
            0.0
        };
        if pct > 0.0 {
            skill_db.state.set_stat(stat, pct);
        }
    }
    skill_reserved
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
    env.constants
        .and_then(|c| c.misc_const("LowPoolThreshold"))
        .unwrap_or(0.5)
}
