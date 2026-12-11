//! Speed, accuracy, critical strikes, and damage for one hit pass.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

use super::super::crit::{Crit, crit};
use super::super::skill::MainSkill;
use super::super::{costs, damage, timing};
use super::breakdown::SkillStage;
use crate::calc::modlib::{hit_chance, modifier, round};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

pub(in crate::calc::offence) const SERVER_TICK_RATE: f64 = 1.0 / 0.033;

fn speed(
    db: &dyn ModStore,
    skill: &MainSkill<'_>,
    env: &Env<'_>,
    cfg: &EvalConfig,
    action: f64,
    totem_action: Option<f64>,
    timing: &timing::Timing,
) -> (f64, f64) {
    let (cooldown, repeats) = (timing.cooldown, timing.repeats);
    let inc = db.sum(ModType::Inc, &["Speed"], cfg);
    let more = db.more(&["Speed"], cfg);
    let rate = round((1.0 + inc / 100.0) * more * 100.0) / 100.0;
    let base_time = skill.base_time(env);
    if base_time <= 0.0 {
        return (0.0, 0.0);
    }
    let raw_rate = if skill.has_type("Warcry") {
        1.0 / timing::warcry::cast_time(db, cfg, action)
    } else {
        let added = db.sum(ModType::Base, &["TotalAttackTime", "TotalCastTime"], cfg);
        1.0 / (base_time / rate + added)
    };
    // Totems apply `TotemActionSpeed`; traps, mines, and triggers ignore player action speed.
    let self_cast = !skill.is_ground_skill() && !skill.has_type("Triggered");
    let cast_rate = if self_cast {
        raw_rate * action
    } else if let Some(totem) = totem_action {
        raw_rate * totem
    } else {
        raw_rate
    };
    let mut final_speed = cast_rate;
    if let Some(cd) = cooldown.filter(|c| *c > 0.0) {
        final_speed = final_speed.min(repeats / cd);
    }
    final_speed = final_speed.min(SERVER_TICK_RATE * repeats);
    (final_speed, cast_rate)
}

/// Uses per second of an attack that alternates between both hands.
fn both_hands_speed(
    env: &Env<'_>,
    off_hand: &MainSkill<'_>,
    off_db: &ModDB<'_>,
    main_speed: f64,
    (action, totem_action): (f64, Option<f64>),
    timing: &timing::Timing,
) -> f64 {
    let cfg = off_hand.config();
    let off_speed = timing::triggers::triggered_speed(off_db, &cfg).map_or_else(
        || speed(off_db, off_hand, env, &cfg, action, totem_action, timing).0,
        |(speed, _)| speed,
    );
    if main_speed == 0.0 || off_speed == 0.0 {
        0.0
    } else {
        2.0 / (1.0 / main_speed + 1.0 / off_speed)
    }
}

/// Sets `Accuracy`, `AccuracyHitChance`, and `HitChance`. Returns the accuracy hit chance.
fn hit(
    db: &dyn ModStore,
    skill: &MainSkill<'_>,
    env: &Env<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> HitAccuracy {
    let accuracy = |names: &[&str]| {
        let base = db.sum(ModType::Base, names, cfg);
        let inc = db.sum(ModType::Inc, names, cfg);
        (base * (1.0 + inc / 100.0) * db.more(names, cfg))
            .floor()
            .max(0.0)
    };
    // Upstream reports `Accuracy` for spells and wielded weapons (not unarmed attacks).
    if !skill.is_attack()
        || env
            .item("Weapon 1")
            .is_some_and(|item| item.weapon.is_some())
    {
        out.set("Accuracy", accuracy(&["Accuracy"]));
    }
    let versus = accuracy(&["Accuracy", "AccuracyVsEnemy"]);
    let evasion = if !skill.is_attack() || db.flag(&["CannotBeEvaded"], cfg) {
        None
    } else {
        Some(round(env.enemy.evasion).max(0.0))
    };
    let hit_mod = evasion.map_or(1.0, |_| modifier(db, cfg, &["HitChance"]));
    let accuracy_chance = evasion.map_or(100.0, |ev| hit_chance(ev, versus) * hit_mod);
    let enemy_block =
        (env.enemy.block.min(100.0) - db.sum(ModType::Base, &["reduceEnemyBlock"], cfg)).max(0.0);
    if !skill.is_attack() {
        out.set("enemyBlockChance", enemy_block);
    }
    out.set("AccuracyHitChance", accuracy_chance);
    out.set("HitChance", accuracy_chance * (1.0 - enemy_block / 100.0));
    HitAccuracy {
        versus,
        evasion,
        hit_mod,
        accuracy_chance,
        enemy_block,
    }
}

pub(in crate::calc::offence) struct HitAccuracy {
    pub versus: f64,
    pub evasion: Option<f64>,
    pub hit_mod: f64,
    pub accuracy_chance: f64,
    pub enemy_block: f64,
}

/// Computes critical strike chance/multiplier and writes the crit outputs for one pass.
fn record_crit(
    db: &dyn ModStore,
    skill: &MainSkill<'_>,
    env: &Env<'_>,
    cfg: &EvalConfig,
    accuracy_chance: f64,
    out: &mut Poe1CalcOutput,
) -> Crit {
    let crit = crit(db, skill, env, cfg, accuracy_chance).unwrap_or(Crit {
        pre_effective: 0.0,
        pre_bifurcate: 0.0,
        chance: 0.0,
        multiplier: 0.0,
        bifurcates: None,
    });
    if !skill.is_attack() {
        out.set("PreBifurcateCritChance", crit.pre_bifurcate);
        if let Some(bifurcates) = crit.bifurcates {
            out.set("CritBifurcates", bifurcates);
        }
    }
    out.set("PreEffectiveCritChance", crit.pre_effective);
    out.set("CritChance", crit.chance);
    out.set("CritMultiplier", crit.multiplier);
    crit
}

/// Speed, hit chance, critical strikes, and average damage of one weapon pass. Sets `TotalDPS`.
/// `off_hand` is the other pass of the first pass of two. Returns the modifiers of attacks that
/// warcries exert, which the other pass also gets.
pub(in crate::calc::offence) fn hit_pass<'a>(
    env: &Env<'a>,
    (skill, off_hand): (&MainSkill<'a>, Option<(&MainSkill<'a>, &ModDB<'_>)>),
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
    capture: &mut impl FnMut(SkillStage<'_>, &MainSkill<'_>, &ModDB<'_>, &EvalConfig),
) -> (timing::Timing, Vec<Mod>) {
    let action_speed = out.stat("ActionSpeedMod").max(f64::EPSILON);
    let timing = timing::calculate(env, skill, db, cfg, out);
    let totem_action = timing::totems::calculate(env, skill, db, cfg, action_speed, out);
    capture(SkillStage::Speed, skill, db, cfg);
    let speeds = (action_speed, totem_action);
    let skill_speed = record_speed(env, skill, (db, cfg), speeds, &timing, out);
    costs::calculate(skill, db, cfg, out);
    let shield_protects = env
        .db
        .flag(&["EnergyShieldProtectsMana"], &EvalConfig::default());
    out.set(
        "ManaCostPayablePool",
        out.stat("ManaUnreserved")
            + if shield_protects {
                out.stat("EnergyShield")
            } else {
                0.0
            },
    );
    // Added damage that depends on the cost, and Manaforged Arrows, read these.
    for stat in [
        "LifeCost",
        "LifeUnreserved",
        "ManaCost",
        "ManaCostPayablePool",
    ] {
        db.state.set_stat(stat, out.stat(stat));
    }
    timing::hit_time::record(skill, db, cfg, out);
    let exerted = if skill.is_off_hand() {
        Vec::new()
    } else {
        let uses = off_hand.map_or(skill_speed, |(off, off_db)| {
            let action = (action_speed, totem_action);
            both_hands_speed(env, off, off_db, skill_speed, action, &timing)
        });
        timing::warcry::exert(env, skill, db, cfg, uses, out)
    };
    let accuracy = hit(db, skill, env, cfg, out);
    capture(SkillStage::Accuracy(&accuracy), skill, db, cfg);
    if skill.is_attack() {
        let acc = out.stats.get("Accuracy").copied().unwrap_or(0.0);
        let life = env.db.state.stats.get("Life").copied().unwrap_or(0.0);
        let cond = if skill.is_off_hand() {
            "OffHandAccRatingHigherThanMaxLife"
        } else {
            "MainHandAccRatingHigherThanMaxLife"
        };
        db.state.set_condition(cond, acc > life);
    }
    capture(SkillStage::Critical, skill, db, cfg);
    let crit = record_crit(db, skill, env, cfg, accuracy.accuracy_chance, out);
    let crit_chance = crit.chance;
    let crit_mult = crit.multiplier;
    damage::prepare_hit(env, skill, db, cfg, &crit, out);
    // A skill with crit chance has crit in the past 8 seconds (`CalcOffence.lua:3316`).
    if crit_chance != 0.0 {
        db.state.set_condition("CritInPast8Sec", true);
    }
    capture(SkillStage::Damage, skill, db, cfg);
    let average_hit = damage::average_hit(env, skill, db, cfg, (crit_chance, crit_mult), out);
    let average = average_hit * out.stat("HitChance") / 100.0;
    out.set("AverageHit", average_hit);
    capture(SkillStage::AverageHit(out), skill, db, cfg);
    out.set("AverageDamage", average);
    timing::frozen_sweep_timing(env, skill, cfg, out);
    record_total_dps(skill, db, cfg, out);
    (timing, exerted)
}

/// Sets `TotalDPS` from the average damage and the hits per second (`CalcOffence.lua:3851`).
pub(super) fn record_total_dps(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let multiplier = timing::dps_multiplier(skill, db, cfg) * quantity_multiplier(db, cfg, out);
    let hits = out.stat("AverageDamage") * timing::hit_rate(out);
    out.set("TotalDPS", hits * multiplier);
}

/// Sets the uses per second of a skill that the player uses, throws as a trap or a mine, or that
/// another skill triggers. Returns it.
fn record_speed(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    (db, cfg): (&ModDB<'_>, &EvalConfig),
    (action_speed, totem_action): (f64, Option<f64>),
    timing: &timing::Timing,
    out: &mut Poe1CalcOutput,
) -> f64 {
    let mut cast_rate = None;
    let thrown = timing::traps::throw_time(env, skill, db, cfg, action_speed, out);
    let (skill_speed, time) = if let Some(thrown) = thrown {
        let time = thrown.max(timing.cooldown.unwrap_or(0.0));
        (1.0 / time, time)
    } else if let Some((speed, time)) = timing::triggers::triggered_speed(db, cfg) {
        out.set("TriggerTime", time);
        (speed, time)
    } else {
        let (speed, rate) = speed(db, skill, env, cfg, action_speed, totem_action, timing);
        timing::totems::apply_fire_once(skill, db, cfg, rate, out);
        cast_rate = Some(rate);
        (speed, if speed == 0.0 { 0.0 } else { 1.0 / speed })
    };
    out.set("Speed", skill_speed);
    // A skill that never triggers has an infinite time, which the outputs do not keep.
    out.set("Time", time);
    // The speed label of the UI reads `CastRate`.
    if !skill.is_attack() {
        out.set("CastRate", cast_rate.unwrap_or(skill_speed));
    }
    skill_speed
}

/// Number of copies of the skill that hit at the same time (`QuantityMultiplier`).
pub(in crate::calc::offence) fn quantity_multiplier(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> f64 {
    let quantity = db.sum(ModType::Base, &["QuantityMultiplier"], cfg).max(1.0);
    if quantity > 1.0 {
        out.set("QuantityMultiplier", quantity);
    }
    quantity
}
