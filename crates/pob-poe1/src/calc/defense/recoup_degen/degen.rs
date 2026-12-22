//! Degeneration of the build and of the enemy, and net regeneration (`CalcDefence.lua:3413-3780`).

use pob_core::mod_db::{ModStore, ModType};

use super::super::pools::{DAMAGE_TYPES, is_elemental};
use super::super::{cfg, flag};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use pob_core::breakdown::degen::{self as breakdown, DegenRow, NetPool, PoolDegen};

/// Crit chance of the enemy above which its critical hits count as a source of Ignite.
const ENEMY_CRIT_THRESHOLD: f64 = 10.1;

fn dot_shift_table(env: &Env<'_>) -> [[f64; 5]; 5] {
    let c = cfg();
    let mut table = [[0.0; 5]; 5];
    for (from_i, from) in DAMAGE_TYPES.iter().enumerate() {
        let mut total = 0.0;
        let ele = is_elemental(from);
        for (to_i, to) in DAMAGE_TYPES.iter().enumerate() {
            if to_i == from_i {
                continue;
            }
            let mut val = env.db.sum(
                ModType::Base,
                &[
                    &format!("{from}DamageTakenAs{to}"),
                    &format!("{from}DamageTakenOverTimeAs{to}"),
                ],
                &c,
            );
            if ele {
                val += env.db.sum(
                    ModType::Base,
                    &[
                        &format!("ElementalDamageTakenAs{to}"),
                        &format!("ElementalDamageTakenOverTimeAs{to}"),
                    ],
                    &c,
                );
            }
            table[from_i][to_i] = val;
            total += val;
        }
        table[from_i][from_i] = (100.0 - total).max(0.0);
    }
    table
}

/// The degeneration of life, mana, and energy shield by each type that has some.
fn degen_pool_split(
    env: &Env<'_>,
    out: &Poe1CalcOutput,
    build_degen: &[f64; 5],
    has_degen: [bool; 5],
) -> [Option<PoolDegen>; 5] {
    let es_regen = out.stat("EnergyShieldRegenRecovery");
    let eb = flag(env, "EnergyShieldProtectsMana");
    std::array::from_fn(|i| {
        if !has_degen[i] {
            return None;
        }
        let kind = DAMAGE_TYPES[i];
        let d = build_degen[i];
        let from_mana =
            (out.stat(&format!("{kind}MindOverMatter")) + out.stat("sharedMindOverMatter")) / 100.0;
        let bypass = out.stat(&format!("{kind}EnergyShieldBypass")) / 100.0;
        Some(if es_regen > 0.0 {
            let (life, energy_shield) = if eb {
                (d * (1.0 - from_mana), d * (1.0 - bypass) * from_mana)
            } else {
                (d * bypass * (1.0 - from_mana), d * (1.0 - bypass))
            };
            PoolDegen {
                life,
                mana: d * bypass * from_mana,
                energy_shield,
            }
        } else {
            PoolDegen {
                life: d * (1.0 - from_mana),
                mana: d * from_mana,
                energy_shield: 0.0,
            }
        })
    })
}

/// One pool of the net regeneration: its name, net regeneration, recoup, and loss over time.
fn net_pool(out: &Poe1CalcOutput, (name, net, recoup, loss): (&str, f64, f64, f64)) -> NetPool {
    NetPool {
        regen: out.stat(&format!("{name}RegenRecovery")),
        recoup,
        loss,
        net,
    }
}

/// The sums of the degeneration of life, mana, and energy shield.
fn drains(split: &[Option<PoolDegen>; 5]) -> (f64, f64, f64) {
    split
        .iter()
        .flatten()
        .fold((0.0, 0.0, 0.0), |(l, m, e), p| {
            (l + p.life, m + p.mana, e + p.energy_shield)
        })
}

/// Degeneration of each type, which types have some, the total, and the rows of the breakdown.
struct Shifted {
    degen: [f64; 5],
    has: [bool; 5],
    total: f64,
    rows: Vec<DegenRow>,
}

/// The degeneration of each type from the `base` degeneration of each type, which can be taken
/// as other types. `source` names the source of each type for the breakdown.
fn shift_degen(
    env: &Env<'_>,
    out: &Poe1CalcOutput,
    base: [f64; 5],
    source: impl Fn(usize) -> Option<String>,
) -> Shifted {
    let shift = dot_shift_table(env);
    let mut shifted = Shifted {
        degen: [0.0; 5],
        has: [false; 5],
        total: 0.0,
        rows: Vec::new(),
    };
    for (from_i, base_val) in base.into_iter().enumerate() {
        if base_val <= 0.0 {
            continue;
        }
        for (to_i, to) in DAMAGE_TYPES.iter().enumerate() {
            let pct = shift[from_i][to_i];
            if pct <= 0.0 {
                continue;
            }
            let mult = out.stat(&format!("{to}TakenDotMult"));
            let total = base_val * (pct / 100.0) * mult;
            shifted.degen[to_i] += total;
            shifted.has[to_i] = true;
            shifted.total += total;
            if out.breakdowns.is_some() {
                shifted.rows.push(DegenRow {
                    source: source(from_i),
                    from: from_i,
                    to: to_i,
                    base: base_val,
                    percent: pct,
                    mult,
                });
            }
        }
    }
    shifted
}

pub(super) fn calc_build_degen(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let c = cfg();
    let base = DAMAGE_TYPES.map(|from| env.db.sum(ModType::Base, &[&format!("{from}Degen")], &c));
    let Shifted {
        degen: build_degen,
        has: has_degen,
        total: total_build_degen,
        rows,
    } = shift_degen(env, out, base, |_| None);
    if total_build_degen == 0.0 {
        return;
    }
    for (i, to) in DAMAGE_TYPES.iter().enumerate() {
        if has_degen[i] {
            out.set(&format!("{to}BuildDegen"), build_degen[i]);
        }
    }
    out.set("TotalBuildDegen", total_build_degen);
    let split = degen_pool_split(env, out, &build_degen, has_degen);
    let (life_drain, mana_drain, shield_drain) = drains(&split);
    let net_life = out.stat("LifeRegenRecovery") - life_drain;
    let net_mana = out.stat("ManaRegenRecovery") - mana_drain;
    let net_es = out.stat("EnergyShieldRegenRecovery") - shield_drain;
    if out.breakdowns.is_some() {
        let pools = [
            ("Life", net_life, 0.0, 0.0),
            ("Mana", net_mana, 0.0, 0.0),
            ("EnergyShield", net_es, 0.0, 0.0),
        ]
        .map(|pool| net_pool(out, pool));
        if let Some(b) = out.breakdown() {
            breakdown::degen_tables(b, ("TotalBuildDegen", "BuildDegen"), &rows);
            breakdown::net_regen(b, "", &split, &pools);
            total_net_regen(b, "", &pools);
        }
    }
    out.set("NetLifeRegen", net_life);
    out.set("NetManaRegen", net_mana);
    out.set("NetEnergyShieldRegen", net_es);
    out.set("TotalNetRegen", net_life + net_mana + net_es);
}

/// Damage over time from the ailments that the hits of the enemy inflict
/// (`CalcDefence.lua:3561-3657`).
fn enemy_ailment_damage(env: &Env<'_>, out: &Poe1CalcOutput) -> [f64; 5] {
    let c = cfg();
    let avoided = |ailment: &str| out.stat(&format!("{ailment}AvoidChance"));
    let effect = |ailment: &str| out.stat(&format!("Self{ailment}Effect"));
    let crit_chance = out.stat("EnemyCritChance");
    let monster = &env.constants.monster;
    let crit_dot_multiplier = monster.critical_ailment_dot_multiplier / 100.0;
    let crit_effect = 1.0
        + crit_chance / 100.0
            * crit_dot_multiplier
            * (1.0 - out.stat("CritExtraDamageReduction") / 100.0);
    let scale = crit_effect / out.stat("EnemyCritEffect");
    let taken = |types: &[&str]| -> f64 {
        types
            .iter()
            .map(|kind| out.stat(&format!("{kind}TakenDamage")))
            .sum()
    };
    let base_chance = env.enemy_db.sum(
        ModType::Base,
        &["IgniteChance", "ElementalAilmentChance"],
        &c,
    );
    let crits_ignite = (crit_chance > ENEMY_CRIT_THRESHOLD || base_chance > 0.0)
        && crit_chance > 0.0
        && !flag(env, "CritsOnYouDontAlwaysApplyElementalAilments");
    let mut damage = [0.0; 5];
    for (kind, value) in DAMAGE_TYPES.iter().zip(&mut damage) {
        *value = match *kind {
            "Fire"
                if (base_chance > 0.0 || crits_ignite)
                    && avoided("Ignite") < 100.0
                    && out.stat("SelfIgniteDuration") != 0.0 =>
            {
                let sources = if env.enemy_db.flag(&["AllDamageIgnites"], &c) {
                    DAMAGE_TYPES.as_slice()
                } else {
                    &["Fire"]
                };
                taken(sources)
                    * env.constants.misc.ignite_percent_base
                    * (1.0 + monster.ignite_damage_final / 100.0)
                    * scale
                    * effect("Ignite")
                    / 100.0
            }
            "Chaos"
                if env.enemy_db.sum(ModType::Base, &["PoisonChance"], &c) > 0.0
                    && avoided("Poison") < 100.0
                    && out.stat("SelfPoisonDuration") != 0.0 =>
            {
                taken(&["Physical", "Chaos"])
                    * env.constants.misc.poison_percent_base
                    * (1.0 + monster.poison_damage_final / 100.0)
                    * scale
                    * effect("Poison")
                    / 100.0
            }
            _ => 0.0,
        };
    }
    damage
}

/// Adds the damage over time of the enemy to `TotalDegen` and the comprehensive net regen.
pub(super) fn calc_enemy_degen(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let base = if env.enemy.damage_type == "DamageOverTime" {
        DAMAGE_TYPES.map(|kind| env.enemy.damage(kind))
    } else {
        enemy_ailment_damage(env, out)
    };
    let Shifted {
        degen: enemy_degen,
        has: has_enemy_degen,
        rows,
        ..
    } = shift_degen(env, out, base, |from| Some(degen_source(env, from)));
    let total_enemy_degen: f64 = enemy_degen.iter().sum();
    if total_enemy_degen == 0.0 {
        return;
    }
    let mut type_degen = [0.0; 5];
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        if has_enemy_degen[i] {
            out.set(&format!("{kind}EnemyDegen"), enemy_degen[i]);
        }
        type_degen[i] = out.stat(&format!("{kind}BuildDegen")) + enemy_degen[i];
    }
    out.set(
        "TotalDegen",
        out.stat("TotalBuildDegen") + total_enemy_degen,
    );
    let split = degen_pool_split(env, out, &type_degen, type_degen.map(|d| d != 0.0));
    let (life_drain, mana_drain, shield_drain) = drains(&split);
    let life = out.stat("LifeRegenRecovery") + out.stat("LifeRecoupRecoveryAvg")
        - life_drain
        - out.stat("LifeLossLostAvg");
    let mana = out.stat("ManaRegenRecovery") + out.stat("ManaRecoupRecoveryAvg") - mana_drain;
    let shield = out.stat("EnergyShieldRegenRecovery") + out.stat("EnergyShieldRecoupRecoveryAvg")
        - shield_drain;
    out.set("ComprehensiveNetLifeRegen", life);
    out.set("ComprehensiveNetManaRegen", mana);
    out.set("ComprehensiveNetEnergyShieldRegen", shield);
    out.set("ComprehensiveTotalNetRegen", life + mana + shield);
    if out.breakdowns.is_some() {
        let pools = [
            ("Life", life, "LifeRecoupRecoveryAvg", "LifeLossLostAvg"),
            ("Mana", mana, "ManaRecoupRecoveryAvg", ""),
            ("EnergyShield", shield, "EnergyShieldRecoupRecoveryAvg", ""),
        ]
        .map(|(name, net, recoup, loss)| {
            net_pool(out, (name, net, out.stat(recoup), out.stat(loss)))
        });
        if let Some(b) = out.breakdown() {
            breakdown::degen_tables(b, ("TotalDegen", "EnemyDegen"), &rows);
            breakdown::net_regen(b, "Comprehensive", &split, &pools);
            total_net_regen(b, "Comprehensive", &pools);
        }
    }
}

/// The source of the degeneration of the enemy from the type `from`: the configuration for
/// damage over time, or the ailment.
fn degen_source(env: &Env<'_>, from: usize) -> String {
    let kind = DAMAGE_TYPES[from];
    let source = if env.enemy.damage_type != "DamageOverTime" {
        if kind == "Fire" { "Ignite" } else { "Poison" }
    } else if env
        .config
        .input_number(&format!("enemy{kind}Damage"))
        .is_some()
    {
        "Config"
    } else {
        "Default"
    };
    source.to_owned()
}

/// `breakdown.TotalNetRegen` of `PoE` 1, which has no ward regeneration.
fn total_net_regen(b: &mut pob_core::breakdown::Breakdowns, prefix: &str, pools: &[NetPool; 3]) {
    let names = ["Life", "Mana", "Energy Shield"];
    let nets: Vec<(&str, f64)> = names
        .into_iter()
        .zip(pools)
        .map(|(name, pool)| (name, pool.net))
        .collect();
    breakdown::total_net_regen(b, prefix, &nets);
}
