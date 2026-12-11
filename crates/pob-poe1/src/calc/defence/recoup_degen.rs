//! Fortification, Rage, post-EHP recoup recovery, prevented life loss over time, build degen,
//! and net regeneration (`CalcPerform.lua` and `CalcDefence.lua`).

use pob_core::mod_db::{Mod, ModFlags, ModStore, ModType};

use super::pools::{DAMAGE_TYPES, is_elemental};
use super::{cfg, flag};
use crate::calc::modlib::modifier;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const BASE_FORTIFY_DURATION: f64 = 6.0;
/// Crit chance of the enemy above which its critical hits count as a source of Ignite.
const ENEMY_CRIT_THRESHOLD: f64 = 10.1;
/// Damage per second of Ignite and Poison as a share of the hit damage (`data.misc`).
const IGNITE_PERCENT_BASE: f64 = 0.9;
const POISON_PERCENT_BASE: f64 = 0.3;
const RECOUP_TYPES: [&str; 3] = ["Life", "Mana", "EnergyShield"];

/// Evaluates Rage stacks, effects, and loss (`CalcPerform.lua:930-950`).
fn calc_rage(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let c = cfg();
    let can_rage = env.db.flag(&["Condition:CanGainRage"], &c)
        || env.db.sum(ModType::Base, &["RageRegen"], &c) > 0.0;
    if !can_rage {
        return;
    }
    let max_stacks = (env.db.sum(ModType::Base, &["MaximumRage"], &c)
        * env.db.more(&["MaximumRage"], &c))
    .floor()
    .max(0.0);
    let min_stacks = env
        .db
        .sum(ModType::Base, &["MinimumRage"], &c)
        .min(max_stacks);
    let rage_config = env.db.get_multiplier("RageStack", &c);
    let floor_min = if min_stacks > 0.0 { min_stacks } else { 0.0 };
    let stacks = rage_config.min(max_stacks).max(floor_min);
    let rage_effect = (stacks * modifier(&env.db, &c, &["RageEffect"])).floor();
    out.set("RageEffect", rage_effect);
    out.set("Rage", stacks);
    out.set("MaximumRage", max_stacks);
    env.db.add_mod(
        Mod::number("Multiplier:RageEffect", ModType::Base, rage_effect).with_source("Base"),
    );
    env.db
        .add_mod(Mod::number("Multiplier:Rage", ModType::Base, stacks).with_source("Base"));
    let dmg_flag = if env.db.flag(&["Condition:RageSpellDamage"], &c) {
        ModFlags::SPELL
    } else {
        ModFlags::ATTACK
    };
    env.db.add_mod(
        Mod::number("Damage", ModType::More, rage_effect)
            .with_flags(dmg_flag)
            .with_source("Rage"),
    );
    if (stacks - max_stacks).abs() < f64::EPSILON {
        env.db.add_mod(Mod::flag("Condition:HaveMaximumRage"));
    }
    out.set(
        "InherentRageLossDelay",
        2.0 + env.db.sum(ModType::Base, &["InherentRageLossDelay"], &c),
    );
    let loss = if env.db.flag(&["InherentRageLossIsPrevented"], &c) {
        0.0
    } else {
        10.0 * (1.0 + env.db.sum(ModType::Inc, &["InherentRageLoss"], &c) / 100.0)
    };
    out.set("InherentRageLoss", loss);
}

/// Evaluates Fortification stacks, duration, and hit mitigation (`CalcPerform.lua:668-697`).
fn calc_fortification(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let c = cfg();
    let has_fortify =
        env.db.flag(&["Fortified"], &c) || env.db.get_multiplier("Fortification", &c) > 0.0;
    let min_fort = env.db.sum(ModType::Base, &["MinimumFortification"], &c);
    let forced = min_fort > 0.0;
    if forced {
        env.db.state.set_condition("Fortified", true);
    }
    if !has_fortify && !forced && !env.db.get_condition("Fortified", &c) {
        return;
    }
    let max_stacks = env
        .db
        .override_val(&["MaximumFortification"], &c)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| env.db.sum(ModType::Base, &["MaximumFortification"], &c))
        .max(0.0);
    let min_stacks = if env.db.flag(&["Condition:HaveMaxFortification"], &c) {
        max_stacks
    } else {
        min_fort
    }
    .min(max_stacks);
    let default_stacks = if has_fortify { max_stacks } else { min_stacks };
    let stacks = env
        .db
        .override_val(&["FortificationStacks"], &c)
        .and_then(|v| v.as_number())
        .unwrap_or(default_stacks)
        .min(max_stacks);
    let (dur_inc, dur_override) = super::super::offence::main_skill_fortify_duration(env);
    let dur_base = dur_override.unwrap_or(BASE_FORTIFY_DURATION);
    let removable = stacks - min_stacks;
    env.db.state.set_stat("RemovableFortification", removable);
    out.set("MaximumFortification", max_stacks);
    out.set("MinimumFortification", min_stacks);
    out.set("RemovableFortification", stacks - min_stacks);
    let over_20 = (stacks - 20.0).max(0.0).min(max_stacks - 20.0);
    for (name, value) in [
        ("FortificationStacks", stacks),
        ("FortificationStacksOver20", over_20),
    ] {
        out.set(name, value);
        env.db.state.set_stat(name, value);
    }
    out.set("FortifyDuration", dur_base * (1.0 + dur_inc / 100.0));
    if env.db.flag(&["Condition:NoFortificationMitigation"], &c) {
        // Upstream shows the number as text.
        out.text
            .insert("FortificationEffect".to_owned(), "0".to_owned());
    } else {
        out.set("FortificationEffect", stacks);
        env.db.add_mod(
            Mod::number("DamageTakenWhenHit", ModType::More, -stacks).with_source("Fortification"),
        );
    }
    if stacks >= max_stacks {
        env.db
            .add_mod(Mod::flag("Condition:HaveMaximumFortification"));
    }
    let prev_buffs = env
        .db
        .state
        .multipliers
        .get("BuffOnSelf")
        .copied()
        .unwrap_or(0.0);
    env.db.state.set_multiplier("BuffOnSelf", prev_buffs + 1.0);
}

/// Applies Fortification and Rage once before offence and EHP calculations.
pub(super) fn fortify_and_rage(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    calc_fortification(env, out);
    calc_rage(env, out);
}

struct RecoupAccum {
    totals: [f64; 3],
    pseudos: [f64; 3],
    pseudo_durs: [f64; 3],
    times: [f64; 3],
    extra_pseudo: [Option<(f64, f64)>; 3],
}

fn recoup_amount_for_type(
    out: &Poe1CalcOutput,
    rtype: &str,
    taken: &[f64],
    total_dmg: f64,
    total_ele: f64,
) -> f64 {
    let mut rec = out.stat(&format!("{rtype}Recoup")) / 100.0 * total_dmg;
    let ele = out.stat(&format!("Elemental{rtype}Recoup"));
    if ele > 0.0 && total_ele > 0.0 {
        rec += ele / 100.0 * total_ele;
    }
    for (j, dtype) in DAMAGE_TYPES.iter().enumerate() {
        let typed = out.stat(&format!("{dtype}{rtype}Recoup"));
        if typed > 0.0 && taken[j] > 0.0 {
            rec += typed / 100.0 * taken[j];
        }
    }
    rec
}

fn apply_pseudo_recoup_transfer(
    env: &Env<'_>,
    out: &Poe1CalcOutput,
    from_idx: usize,
    raw_pseudo: f64,
    dur: f64,
    extra_pseudo: &mut [Option<(f64, f64)>; 3],
) {
    let from = RECOUP_TYPES[from_idx];
    for (k, other) in RECOUP_TYPES.iter().enumerate().skip(from_idx + 1) {
        let can_transfer = flag(env, &format!("{from}RegenerationRecovers{other}"))
            && !flag(env, &format!("UnaffectedBy{other}Regen"))
            && !flag(env, &format!("No{other}Regen"))
            && !flag(env, &format!("CannotGain{other}"));
        if can_transfer {
            let from_rate = out.stat(&format!("{from}RecoveryRateMod"));
            if from_rate > 0.0 {
                let ratio = out.stat(&format!("{other}RecoveryRateMod")) / from_rate;
                extra_pseudo[k] = Some((raw_pseudo * ratio, dur));
            }
        }
    }
}

fn accumulate_recoup(
    env: &Env<'_>,
    out: &Poe1CalcOutput,
    taken: &[f64],
    phys_mitigated: f64,
) -> RecoupAccum {
    let total_dmg: f64 = taken.iter().sum();
    let total_ele: f64 = DAMAGE_TYPES
        .iter()
        .enumerate()
        .filter(|(_, k)| is_elemental(k))
        .map(|(i, _)| taken[i])
        .sum();
    let mut acc = RecoupAccum {
        totals: [0.0; 3],
        pseudos: [0.0; 3],
        pseudo_durs: [4.0; 3],
        times: [4.0; 3],
        extra_pseudo: [None; 3],
    };
    for (i, rtype) in RECOUP_TYPES.iter().enumerate() {
        if flag(env, &format!("3Second{rtype}Recoup")) || flag(env, "3SecondRecoup") {
            acc.times[i] = 3.0;
        }
        acc.totals[i] = recoup_amount_for_type(out, rtype, taken, total_dmg, total_ele);
        let raw_pseudo = out.stat(&format!("PhysicalDamageMitigated{rtype}PseudoRecoup")) / 100.0
            * phys_mitigated;
        let dur_key = format!("PhysicalDamageMitigated{rtype}PseudoRecoupDuration");
        let dur = out.stats.get(&dur_key).copied().unwrap_or(4.0);
        acc.pseudo_durs[i] = dur;
        if raw_pseudo != 0.0 {
            apply_pseudo_recoup_transfer(env, out, i, raw_pseudo, dur, &mut acc.extra_pseudo);
        }
        acc.pseudos[i] = if flag(env, &format!("UnaffectedBy{rtype}Regen")) {
            0.0
        } else {
            raw_pseudo
        };
    }
    acc
}

fn calc_recoup(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    if out.stat("anyRecoup") <= 0.0 || env.enemy.damage_type == "DamageOverTime" {
        return;
    }
    let taken: Vec<f64> = DAMAGE_TYPES
        .iter()
        .map(|k| out.stat(&format!("{k}RecoupableDamageTaken")))
        .collect();
    let phys_mitigated = out.stat("NumberOfMitigatedDamagingHits")
        * (out.stat("PhysicalTakenDamage") - out.stat("PhysicalTakenHit"));
    let acc = accumulate_recoup(env, out, &taken, phys_mitigated);
    let survival = out.stat("EHPSurvivalTime");
    for (i, rtype) in RECOUP_TYPES.iter().enumerate() {
        let extra_max = acc.extra_pseudo[i].map_or(0.0, |(v, d)| v / d);
        let extra_avg = acc.extra_pseudo[i].map_or(0.0, |(v, d)| v / (survival + d));
        out.set(&format!("Total{rtype}RecoupRecovery"), acc.totals[i]);
        out.set(&format!("Total{rtype}PseudoRecoup"), acc.pseudos[i]);
        out.set(
            &format!("{rtype}RecoupRecoveryMax"),
            acc.totals[i] / acc.times[i] + acc.pseudos[i] / acc.pseudo_durs[i] + extra_max,
        );
        out.set(
            &format!("{rtype}RecoupRecoveryAvg"),
            acc.totals[i] / (survival + acc.times[i])
                + acc.pseudos[i] / (survival + acc.pseudo_durs[i])
                + extra_avg,
        );
    }
}

fn calc_prevented_life_loss(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    if out.stat("preventedLifeLossTotal") > 0.0
        && out.stats.contains_key("LifeLossLostOverTime")
        && out.stats.contains_key("LifeBelowHalfLossLostOverTime")
    {
        let c = cfg();
        let lost_pct = env.db.sum(ModType::Base, &["LifeLossBelowHalfLost"], &c) / 100.0;
        let total_lost =
            out.stat("LifeLossLostOverTime") + out.stat("LifeBelowHalfLossLostOverTime") * lost_pct;
        let survival = out.stat("EHPSurvivalTime");
        out.set("LifeLossLostMax", total_lost / 4.0);
        out.set("LifeLossLostAvg", total_lost / (survival + 4.0));
    }
    let rec_avg = out.stat("LifeRecoupRecoveryAvg");
    let prev_total = out.stat("preventedLifeLossTotal");
    if rec_avg > 0.0 || prev_total > 0.0 {
        out.set(
            "netLifeRecoupAndLossLostOverTimeMax",
            out.stat("LifeRecoupRecoveryMax") - out.stat("LifeLossLostMax"),
        );
        out.set(
            "netLifeRecoupAndLossLostOverTimeAvg",
            rec_avg - out.stat("LifeLossLostAvg"),
        );
        if rec_avg > 0.0 && prev_total > 0.0 {
            out.set_flag("showNetRecoup", true);
        }
    }
}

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

fn degen_pool_split(
    env: &Env<'_>,
    out: &Poe1CalcOutput,
    build_degen: &[f64; 5],
    has_degen: [bool; 5],
) -> (f64, f64, f64) {
    let es_regen = out.stat("EnergyShieldRegenRecovery");
    let eb = flag(env, "EnergyShieldProtectsMana");
    let (mut life_drain, mut mana_drain, mut shield_drain) = (0.0, 0.0, 0.0);
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        if !has_degen[i] {
            continue;
        }
        let d = build_degen[i];
        let from_mana =
            (out.stat(&format!("{kind}MindOverMatter")) + out.stat("sharedMindOverMatter")) / 100.0;
        let bypass = out.stat(&format!("{kind}EnergyShieldBypass")) / 100.0;
        if es_regen > 0.0 {
            if eb {
                life_drain += d * (1.0 - from_mana);
                shield_drain += d * (1.0 - bypass) * from_mana;
            } else {
                life_drain += d * bypass * (1.0 - from_mana);
                shield_drain += d * (1.0 - bypass);
            }
            mana_drain += d * bypass * from_mana;
        } else {
            life_drain += d * (1.0 - from_mana);
            mana_drain += d * from_mana;
        }
    }
    (life_drain, mana_drain, shield_drain)
}

fn calc_build_degen(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let c = cfg();
    let shift = dot_shift_table(env);
    let mut build_degen = [0.0; 5];
    let mut has_degen = [false; 5];
    let mut total_build_degen = 0.0;
    for (from_i, from) in DAMAGE_TYPES.iter().enumerate() {
        let base_val = env.db.sum(ModType::Base, &[&format!("{from}Degen")], &c);
        if base_val <= 0.0 {
            continue;
        }
        for (to_i, to) in DAMAGE_TYPES.iter().enumerate() {
            let pct = shift[from_i][to_i];
            if pct > 0.0 {
                let total = base_val * (pct / 100.0) * out.stat(&format!("{to}TakenDotMult"));
                build_degen[to_i] += total;
                has_degen[to_i] = true;
                total_build_degen += total;
            }
        }
    }
    if total_build_degen == 0.0 {
        return;
    }
    for (i, to) in DAMAGE_TYPES.iter().enumerate() {
        if has_degen[i] {
            out.set(&format!("{to}BuildDegen"), build_degen[i]);
        }
    }
    out.set("TotalBuildDegen", total_build_degen);
    let (life_drain, mana_drain, shield_drain) =
        degen_pool_split(env, out, &build_degen, has_degen);
    let net_life = out.stat("LifeRegenRecovery") - life_drain;
    let net_mana = out.stat("ManaRegenRecovery") - mana_drain;
    let net_es = out.stat("EnergyShieldRegenRecovery") - shield_drain;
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
    let crit_effect =
        1.0 + crit_chance / 100.0 * 0.5 * (1.0 - out.stat("CritExtraDamageReduction") / 100.0);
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
                taken(sources) * IGNITE_PERCENT_BASE * scale * effect("Ignite") / 100.0
            }
            "Chaos"
                if env.enemy_db.sum(ModType::Base, &["PoisonChance"], &c) > 0.0
                    && avoided("Poison") < 100.0
                    && out.stat("SelfPoisonDuration") != 0.0 =>
            {
                taken(&["Physical", "Chaos"]) * POISON_PERCENT_BASE * scale * effect("Poison")
                    / 100.0
            }
            _ => 0.0,
        };
    }
    damage
}

/// Adds the damage over time of the enemy to `TotalDegen` and the comprehensive net regen.
fn calc_enemy_degen(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let base = if env.enemy.damage_type == "DamageOverTime" {
        DAMAGE_TYPES.map(|kind| env.enemy.damage(kind))
    } else {
        enemy_ailment_damage(env, out)
    };
    let shift = dot_shift_table(env);
    let mut enemy_degen = [0.0; 5];
    let mut has_enemy_degen = [false; 5];
    for (from_i, base_val) in base.into_iter().enumerate() {
        if base_val <= 0.0 {
            continue;
        }
        for (to_i, to) in DAMAGE_TYPES.iter().enumerate() {
            let pct = shift[from_i][to_i];
            if pct > 0.0 {
                enemy_degen[to_i] +=
                    base_val * (pct / 100.0) * out.stat(&format!("{to}TakenDotMult"));
                has_enemy_degen[to_i] = true;
            }
        }
    }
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
    let (life_drain, mana_drain, shield_drain) =
        degen_pool_split(env, out, &type_degen, type_degen.map(|d| d != 0.0));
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
}

/// Runs post-EHP recoup, prevented life loss over time, and build and enemy degen stages.
pub(super) fn calculate(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    calc_recoup(env, out);
    calc_prevented_life_loss(env, out);
    calc_build_degen(env, out);
    calc_enemy_degen(env, out);
}
