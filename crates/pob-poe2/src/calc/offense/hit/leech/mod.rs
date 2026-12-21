//! Life, mana, and energy shield leech from hits (`CalcOffence.lua:482-660`, `:4604-4757`, and
//! `:5128-5306`).

mod breakdown;
mod combine;
mod hand;

use pob_core::BreakdownUnit::{Multiplier, Number, PerSecond, Percent};
use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, ModFlags, ModType};

use super::super::HandResult;
use super::stats::HitStatsInput;
use crate::calc::damage::TYPES;
use crate::calc::output::CalcOutput;
use combine::{CombinedLeech, combine};
use hand::{HandLeech, TypePercents, hand_leech};

const RESOURCES: [&str; 3] = ["Life", "Mana", "EnergyShield"];
const LIFE: usize = 0;
const MANA: usize = 1;
const ENERGY_SHIELD: usize = 2;

fn modifier(inp: &HitStatsInput<'_>, name: &str, cfg: &EvalConfig) -> f64 {
    (1.0 + inp.db.sum(ModType::Inc, &[name], cfg) / 100.0) * inp.db.more(&[name], cfg)
}

fn combine_resources(inp: &HitStatsInput<'_>, hands: &[[HandLeech; 3]]) -> [CombinedLeech; 3] {
    [LIFE, MANA, ENERGY_SHIELD].map(|slot| combine(inp, hands, slot))
}

/// Leech resistance in percent that enemies have at their level.
fn enemy_resistance(inp: &HitStatsInput<'_>) -> f64 {
    inp.constants
        .monster_tables
        .leech_resistance
        .at_level(inp.env.enemy_level)
        / 100.0
}

/// Multiplier of the leech resistance that enemies have at their level.
fn enemy_resistance_mod(inp: &HitStatsInput<'_>) -> f64 {
    ((100.0 - enemy_resistance(inp)) / 100.0).max(0.0)
}

/// Final leech of one resource.
#[derive(Debug, Clone, Copy, Default)]
struct FinalLeech {
    instances: f64,
    instant_amount: f64,
    instant_rate: f64,
    over_time_rate: f64,
    total_amount: f64,
    total_rate: f64,
    per_hit: f64,
}

/// Final leech of each resource, from the combined hands (`CalcOffence.lua:5128-5262`).
fn final_leech(
    inp: &HitStatsInput<'_>,
    out: &CalcOutput,
    combined: &[CombinedLeech; 3],
) -> [FinalLeech; 3] {
    let cfg = &inp.passes[0].cfg;
    let hit_rate = inp.comb.hit_chance / 100.0
        * inp.comb.hit_speed.unwrap_or(inp.comb.speed)
        * inp.comb.dps_multiplier;
    let resistance_mod = enemy_resistance_mod(inp);
    let mut result = [FinalLeech::default(); 3];
    for (slot, resource) in RESOURCES.iter().enumerate() {
        let c = &combined[slot];
        let scale = modifier(inp, &format!("{resource}LeechAmount"), cfg).max(0.0) * resistance_mod;
        let recovery = out
            .number(&format!("{resource}RecoveryRateMod"))
            .unwrap_or(1.0);
        let over_time = 1.0 - c.instant_proportion;
        let average = c.average * scale;
        let over_time_amount = c.active_amount * scale * over_time;
        let leech = &mut result[slot];
        leech.instances = c.active_instances;
        leech.instant_amount = average * c.instant_proportion;
        if !inp.show_average.skill {
            leech.instant_rate = leech.instant_amount * hit_rate;
        }
        if c.duration > 0.0 {
            leech.over_time_rate =
                over_time_amount / c.duration * recovery * c.active_instances.min(1.0);
        }
        leech.total_amount = over_time_amount + leech.instant_amount;
        leech.total_rate = leech.instant_rate + leech.over_time_rate;
        let recovered_per_hit = if inp.show_average.skill {
            over_time_amount * c.active_instances.min(1.0)
        } else {
            average * over_time
        };
        leech.per_hit = leech.instant_amount + recovered_per_hit * recovery;
    }
    let global = EvalConfig::default();
    if inp.db.flag(&["UnaffectedByNonInstantLifeLeech"], &global) {
        let life = &mut result[LIFE];
        life.over_time_rate = 0.0;
        life.instances = 0.0;
        life.total_amount = life.instant_amount;
        life.total_rate = life.instant_rate;
        life.per_hit = life.instant_amount;
    }
    if inp.db.flag(&["ImmortalAmbition"], &global) {
        let life = result[LIFE];
        let energy_shield = &mut result[ENERGY_SHIELD];
        energy_shield.total_rate += life.total_rate;
        energy_shield.total_amount += life.total_amount;
        energy_shield.per_hit += life.per_hit;
        result[LIFE] = FinalLeech {
            total_rate: 0.0,
            total_amount: 0.0,
            per_hit: 0.0,
            ..life
        };
    }
    result
}

/// Emits the leech of one resource of a pass in the output table `prefix`
/// (`CalcOffence.lua:4635-4756`).
fn record_hand(
    out: &mut CalcOutput,
    (prefix, resource): (&str, &str),
    hand: &HandLeech,
    crit_chance: f64,
) {
    let mut set =
        |name: &str, value: f64| out.set(&format!("{prefix}{resource}Leech{name}"), value);
    for (tag, amount) in [("Hit", hand.hit), ("Crit", hand.crit)] {
        set(&format!("Amount{tag}Min"), amount.min);
        set(&format!("Amount{tag}Max"), amount.max);
        set(&format!("Amount{tag}Avg"), amount.average);
    }
    set("InstantProportion", hand.instant_proportion);
    set("Duration", hand.duration);
    set("Instances", hand.instances);
    set("AmountAvg", hand.average);
    set("ActiveInstances", hand.active.instances);
    set("CritActiveChance", hand.active.crit_chance);
    let effective = if hand.instant_proportion >= 1.0 {
        hand.average
    } else {
        hand.active.amount
    };
    set("BaseEffective", effective);
    let (min, max) = breakdown::base_range(hand, crit_chance);
    set("BaseMin", min);
    set("BaseMax", max);
}

/// Emits the leech of a pass for every resource in the output table `prefix`.
fn record_hands(
    (prefix, hand): (&str, &HandResult),
    out: &mut CalcOutput,
    leech: &[HandLeech; 3],
    percents: &TypePercents,
) {
    for (slot, resource) in RESOURCES.iter().enumerate() {
        record_hand(
            out,
            (prefix, resource),
            &leech[slot],
            hand.crit_chance / 100.0,
        );
        if !hand.cfg.flags.contains(ModFlags::HIT) {
            continue;
        }
        for (index, kind) in TYPES.iter().enumerate() {
            if hand.hits.can_deal[index] {
                let key = format!("{prefix}{resource}LeechFrom{kind}");
                out.set(&key, percents[slot][index]);
            }
        }
    }
}

/// Emits leech. Needs the gain on hit outputs.
pub(super) fn record(inp: &HitStatsInput<'_>, out: &mut CalcOutput) {
    let hands: Vec<([HandLeech; 3], TypePercents)> = inp
        .passes
        .iter()
        .map(|hand| hand_leech(inp, hand))
        .collect();
    for (table, (leech, percents)) in inp.pass_tables().zip(&hands) {
        record_hands(table, out, leech, percents);
    }
    let hands: Vec<[HandLeech; 3]> = hands.into_iter().map(|(leech, _)| leech).collect();
    let combined = combine_resources(inp, &hands);
    let leech = final_leech(inp, out, &combined);
    for (slot, resource) in RESOURCES.iter().enumerate() {
        let (c, f) = (&combined[slot], &leech[slot]);
        let mut set = |name: &str, value: f64| out.set(&format!("{resource}Leech{name}"), value);
        set("InstantProportion", c.instant_proportion);
        set("Duration", c.duration);
        set("AmountAvg", c.average);
        set("Instances", f.instances);
        set("AmountInstant", f.instant_amount);
        set("RateInstant", f.instant_rate);
        set("RateOverTime", f.over_time_rate);
        set("AmountTotal", f.total_amount);
        set("RateTotal", f.total_rate);
        set("AmountPerHit", f.per_hit);
        let (key, leech, on_hit) = if inp.show_average.skill {
            ("GainPerHit", f.per_hit, "OnHit")
        } else {
            ("GainRate", f.total_rate, "OnHitRate")
        };
        let on_hit = out.number(&format!("{resource}{on_hit}")).unwrap_or(0.0);
        out.set(&format!("{resource}Leech{key}"), leech + on_hit);
    }
    if out.breakdowns.is_some() {
        breakdown::write(inp, out, &hands, (&combined, &leech));
    }
}

/// Captures the formula of `<resource>LeechGainRate`.
pub(super) fn capture(b: &mut StatBreakdown, inp: &HitStatsInput<'_>, out: &CalcOutput) {
    let Some(resource) = b.stat_key.strip_suffix("LeechGainRate").map(str::to_owned) else {
        return;
    };
    let Some(slot) = RESOURCES.iter().position(|name| *name == resource) else {
        return;
    };
    let cfg = &inp.passes[0].cfg;
    let hands: Vec<[HandLeech; 3]> = inp
        .passes
        .iter()
        .map(|hand| hand_leech(inp, hand).0)
        .collect();
    let combined = combine_resources(inp, &hands)[slot];
    let number = |name: &str| out.number(&format!("{resource}{name}")).unwrap_or(0.0);
    b.add_components(&[
        ("Strongest active leech", combined.active_amount, Number),
        ("Average leech per hit", combined.average, Number),
        (
            "Amount of leech",
            modifier(inp, &format!("{resource}LeechAmount"), cfg).max(0.0),
            Multiplier,
        ),
        (
            "Enemy leech resistance",
            100.0 - enemy_resistance_mod(inp) * 100.0,
            Percent,
        ),
        (
            "Instant leech",
            combined.instant_proportion * 100.0,
            Percent,
        ),
        ("Leech duration in seconds", combined.duration, Number),
        ("Active leech instances", combined.active_instances, Number),
        ("Recovery rate", number("RecoveryRateMod"), Multiplier),
        ("Instant leech rate", number("LeechRateInstant"), PerSecond),
        (
            "Leech over time rate",
            number("LeechRateOverTime"),
            PerSecond,
        ),
        ("Gain on hit", number("OnHitRate"), PerSecond),
    ]);
    let mut names = vec![
        format!("Damage{resource}Leech"),
        format!("ElementalDamage{resource}Leech"),
    ];
    names.extend(
        TYPES
            .iter()
            .map(|kind| format!("{kind}Damage{resource}Leech")),
    );
    names.push(format!("Instant{resource}Leech"));
    names.push(format!("{resource}OnHit"));
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    b.add_entries(inp.db, ModType::Base, &names, cfg);
    b.add_scaling_entries(
        inp.db,
        &[
            &format!("{resource}LeechAmount"),
            &format!("{resource}LeechRate"),
        ],
        cfg,
    );
    let recovery = format!("{resource}RecoveryRate");
    b.add_scaling_entries(&inp.env.db, &[&recovery], &EvalConfig::default());
}
