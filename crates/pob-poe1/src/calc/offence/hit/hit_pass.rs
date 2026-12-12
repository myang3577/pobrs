//! Speed, accuracy, critical strikes, and damage for one hit pass.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

use super::super::crit::{Crit, crit};
use super::super::skill::MainSkill;
use super::super::skill_funcs::{self, SkillFunc};
use super::super::timing::trauma::TraumaRates;
use super::super::{costs, damage, skill_misc, timing};
use super::breakdown::SkillStage;
use super::crit_dot;
use super::weapons::pass_speed::{self, SpeedBranch};
use crate::calc::breakdown::calcs::offence::crit::{self as crit_breakdown, CritSteps};
use crate::calc::breakdown::calcs::offence::damage as damage_breakdown;
use crate::calc::breakdown::calcs::offence::hit::{self as breakdown, Rating};
use crate::calc::modlib::{self, hit_chance, modifier, round, skill_data_flag};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Stats with the accuracy of the main hand, and its accuracy against the enemy, which the off
/// hand pass gets.
pub(super) const MAIN_HAND_ACCURACY: [&str; 2] = ["MainHandAccuracy", "MainHandAccuracyVsEnemy"];

pub(in crate::calc::offence) const SERVER_TICK_RATE: f64 = 1.0 / 0.033;

fn speed(
    db: &dyn ModStore,
    skill: &MainSkill<'_>,
    cfg: &EvalConfig,
    action: f64,
    totem_action: Option<f64>,
    timing: &timing::Timing,
) -> (f64, Option<f64>) {
    let (cooldown, repeats) = (timing.cooldown, timing.repeats);
    if skill_data_flag(db, cfg, "fixedCastTime") {
        let time = skill.skill.cast_time.unwrap_or(1.0);
        return (1.0 / time, None);
    }
    let inc = db.sum(ModType::Inc, &["Speed"], cfg);
    let more = db.more(&["Speed"], cfg);
    let rate = round((1.0 + inc / 100.0) * more * 100.0) / 100.0;
    // An instant skill has no speed, unless it is triggered: then its rate is infinite, and only
    // its cooldown and the server tick limit it (`CalcOffence.lua:2300, 2436-2466`).
    let base_time = skill.base_time(db, cfg);
    if base_time <= 0.0 && !skill_data_flag(db, cfg, "triggered") {
        return (0.0, None);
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
    if !skill.has_type("Channel") {
        final_speed = final_speed.min(SERVER_TICK_RATE * repeats);
    }
    if !final_speed.is_finite() {
        return (0.0, None);
    }
    (final_speed, cast_rate.is_finite().then_some(cast_rate))
}

/// Uses per second of an attack that alternates between both hands.
fn both_hands_speed(
    off_hand: &MainSkill<'_>,
    off_db: &ModDB<'_>,
    main_speed: f64,
    (action, totem_action): (f64, Option<f64>),
    timing: &timing::Timing,
) -> f64 {
    let cfg = off_hand.config();
    let off_speed = timing::triggers::triggered_speed(off_db, &cfg).map_or_else(
        || speed(off_db, off_hand, &cfg, action, totem_action, timing).0,
        |(speed, _)| speed,
    );
    if main_speed == 0.0 || off_speed == 0.0 {
        0.0
    } else {
        2.0 / (1.0 / main_speed + 1.0 / off_speed)
    }
}

/// Accuracy of the main hand, and its accuracy against the enemy, if attacks of the off hand use
/// them.
fn main_hand_accuracy(skill: &MainSkill<'_>, db: &dyn ModStore) -> Option<[f64; 2]> {
    let flag = ["Condition:OffHandAccuracyIsMainHandAccuracy"];
    if !skill.is_off_hand() || !db.flag(&flag, &EvalConfig::default()) {
        return None;
    }
    let stats = &db.state().stats;
    let [accuracy, versus] = MAIN_HAND_ACCURACY.map(|name| stats.get(name).copied());
    Some([accuracy?, versus?])
}

/// Sets `Accuracy`, `AccuracyHitChance`, and `HitChance`. Returns the accuracy hit chance.
fn hit(
    db: &dyn ModStore,
    skill: &MainSkill<'_>,
    env: &Env<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> HitAccuracy {
    let rating = |names: &[&str]| {
        let base = db.sum(ModType::Base, names, cfg);
        let inc = db.sum(ModType::Inc, names, cfg);
        let more = db.more(names, cfg);
        let total = (base * (1.0 + inc / 100.0) * more).floor().max(0.0);
        Rating {
            base,
            inc,
            more,
            total,
        }
    };
    let ratings = [&["Accuracy"][..], &["Accuracy", "AccuracyVsEnemy"]].map(rating);
    let [own, versus] =
        main_hand_accuracy(skill, db).unwrap_or_else(|| [ratings[0].total, ratings[1].total]);
    out.set("Accuracy", own);
    if let Some(b) = out.breakdown() {
        if main_hand_accuracy(skill, db).is_some() {
            breakdown::main_hand_accuracy(b, own);
        } else {
            breakdown::accuracy(b, &ratings[0], &ratings[1]);
        }
    }
    let always_hits = !skill.is_attack()
        || db.flag(&["CannotBeEvaded"], cfg)
        || skill_data_flag(db, cfg, "cannotBeEvaded")
        || env.mode.effective() && env.enemy_db.flag(&["CannotEvade"], &EvalConfig::default());
    let evasion = if always_hits {
        None
    } else {
        Some(
            round(modlib::value(
                &env.enemy_db,
                &EvalConfig::default(),
                "Evasion",
            ))
            .max(0.0),
        )
    };
    let hit_mod = evasion.map_or(1.0, |_| modifier(db, cfg, &["HitChance"]));
    let accuracy_chance = evasion.map_or(100.0, |ev| hit_chance(ev, versus) * hit_mod);
    let enemy_block = enemy_block_chance(db, skill, env, cfg);
    out.set("enemyBlockChance", enemy_block);
    if enemy_block > 0.0 && !skill.is_attack() {
        out.set_flag("enemyHasSpellBlock", true);
    }
    out.set("AccuracyHitChance", accuracy_chance);
    let chance = accuracy_chance * (1.0 - enemy_block / 100.0);
    out.set("HitChance", chance);
    if let Some(b) = out.breakdown() {
        if let Some(evasion) = evasion {
            let level = (env.enemy_level, env.config.enemy_level().is_some());
            breakdown::accuracy_hit_chance(b, level, evasion, accuracy_chance);
        }
        breakdown::block_hit_chance(b, accuracy_chance, enemy_block, chance);
    }
    HitAccuracy {
        versus,
        evasion,
        hit_mod,
        accuracy_chance,
        enemy_block,
    }
}

/// Chance that the enemy blocks the hit (`CalcOffence.lua:2270-2274`).
fn enemy_block_chance(
    db: &dyn ModStore,
    skill: &MainSkill<'_>,
    env: &Env<'_>,
    cfg: &EvalConfig,
) -> f64 {
    let cannot_block = skill.is_attack()
        && env
            .enemy_db
            .flag(&["CannotBlockAttacks"], &EvalConfig::default());
    if cannot_block {
        return 0.0;
    }
    let block = env.enemy_db.sum(ModType::Base, &["BlockChance"], cfg);
    (block.min(100.0) - db.sum(ModType::Base, &["reduceEnemyBlock"], cfg)).max(0.0)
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
    (accuracy_chance, repeats): (f64, f64),
    out: &mut Poe1CalcOutput,
) -> Crit {
    let detailed = out.breakdowns.is_some();
    let crit = crit(db, skill, env, cfg, (accuracy_chance, repeats, detailed)).unwrap_or(Crit {
        pre_effective: 0.0,
        pre_bifurcate: 0.0,
        chance: 0.0,
        multiplier: 0.0,
        bifurcates: None,
        steps: CritSteps::default(),
        enemy_extra: None,
        bifurcate_rolls: None,
    });
    crit_breakdowns(&crit, out);
    out.set("PreBifurcateCritChance", crit.pre_bifurcate);
    if let Some(bifurcates) = crit.bifurcates {
        out.set("CritBifurcates", bifurcates);
    }
    out.set("PreEffectiveCritChance", crit.pre_effective);
    out.set("CritChance", crit.chance);
    out.set("CritMultiplier", crit.multiplier);
    crit
}

/// Runs the rule of a single skill.
fn run_skill_func(
    rule: fn(&mut SkillFunc<'_, '_>),
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    rule(&mut SkillFunc {
        env,
        skill,
        db,
        cfg,
        out,
    });
}

/// Which hit pass of a skill to run.
#[derive(Clone, Copy)]
pub(in crate::calc::offence) enum HitPass<'p, 'e> {
    /// The pass of a skill that hits with one weapon, or without a weapon.
    Only,
    /// The main hand pass, with the skill and the base modifiers of the off hand pass.
    First(&'p MainSkill<'e>, &'p ModDB<'p>),
    /// The off hand pass after the main hand pass.
    Second,
}

/// Result of a hit pass.
pub(in crate::calc::offence) struct PassResult {
    pub(in crate::calc::offence) timing: timing::Timing,
    /// Modifiers of attacks that warcries exert, which the second pass also gets.
    pub(in crate::calc::offence) exerted: Vec<Mod>,
    /// Stats that the pass of an attack has apart from the skill output ([`pass_speed::stats`]).
    pub(in crate::calc::offence) branch_stats: Poe1CalcOutput,
}

/// Speed, hit chance, critical strikes, and average damage of one weapon pass. Sets `TotalDPS`.
pub(in crate::calc::offence) fn hit_pass<'a>(
    env: &Env<'a>,
    (skill, pass): (&MainSkill<'a>, HitPass<'_, 'a>),
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
    capture: &mut impl FnMut(SkillStage<'_>, &MainSkill<'_>, &ModDB<'_>, &EvalConfig),
) -> PassResult {
    let action_speed = out.stat("ActionSpeedMod").max(f64::EPSILON);
    run_skill_func(skill_funcs::pre_skill_type, env, skill, db, cfg, out);
    let timing = timing::calculate(env, skill, db, cfg, out);
    skill_misc::calc_projectiles_and_chains(env, skill, db, cfg, out);
    damage::share_projectile_stats(db, out);
    run_skill_func(skill_funcs::before_speed, env, skill, db, cfg, out);
    let totem_action = timing::totems::calculate(env, skill, db, cfg, action_speed, out);
    let accuracy = hit(db, skill, env, cfg, out);
    // Modifiers such as attack speed per accuracy read the accuracy of the hand.
    if skill.is_attack() {
        db.state.set_stat("Accuracy", out.stat("Accuracy"));
        if !skill.is_off_hand() {
            let values = [out.stat("Accuracy"), accuracy.versus];
            for (name, value) in MAIN_HAND_ACCURACY.into_iter().zip(values) {
                db.state.set_stat(name, value);
            }
        }
    }
    let rates = TraumaRates {
        base_time: skill.base_time(db, cfg),
        action_speed,
        repeats: timing.repeats,
        dual_wield: skill.is_off_hand() || skill.off_hand_pass(env).is_some(),
    };
    timing::trauma::apply(db, cfg, &rates, out);
    capture(SkillStage::Speed, skill, db, cfg);
    let speeds = (action_speed, totem_action);
    let (skill_speed, branch) = record_speed(env, skill, (db, cfg), speeds, &timing, out);
    costs::calculate(skill, db, cfg, out);
    record_payable_pool(env, out);
    // Added damage that depends on the cost, and Manaforged Arrows, read these.
    for stat in [
        "LifeCost",
        "LifeUnreserved",
        "ManaCost",
        "ManaCostPayablePool",
    ] {
        db.state.set_stat(stat, out.stat(stat));
    }
    run_skill_func(skill_funcs::pre_damage, env, skill, db, cfg, out);
    let uses = match pass {
        HitPass::Only => Some(skill_speed),
        HitPass::First(off, off_db) => {
            let action = (action_speed, totem_action);
            Some(both_hands_speed(off, off_db, skill_speed, action, &timing))
        }
        HitPass::Second => None,
    };
    let exerted = uses.map_or_default(|uses| timing::warcry::exert(env, skill, db, cfg, uses, out));
    run_skill_func(skill_funcs::after_speed, env, skill, db, cfg, out);
    capture(SkillStage::Accuracy(&accuracy), skill, db, cfg);
    if skill.is_attack() {
        compare_accuracy_to_life(env, skill, db, out);
    }
    capture(SkillStage::Critical, skill, db, cfg);
    let crit = record_crit(
        db,
        skill,
        env,
        cfg,
        (accuracy.accuracy_chance, timing.repeats),
        out,
    );
    let crit_chance = crit.chance;
    let crit_mult = crit.multiplier;
    crit_dot::apply(env, db, cfg);
    run_skill_func(skill_funcs::post_crit, env, skill, db, cfg, out);
    damage::prepare_hit(env, skill, db, cfg, &crit, out);
    // A skill with crit chance has crit in the past 8 seconds (`CalcOffence.lua:3316`).
    if crit_chance != 0.0 {
        db.state.set_condition("CritInPast8Sec", true);
    }
    capture(SkillStage::Damage, skill, db, cfg);
    let average_hit = damage::average_hit(env, skill, db, cfg, (crit_chance, crit_mult), out);
    skill_funcs::record_explosion_hit(env, skill, (db, cfg), average_hit, out);
    let average = average_hit * out.stat("HitChance") / 100.0;
    out.set("AverageHit", average_hit);
    capture(SkillStage::AverageHit(out), skill, db, cfg);
    out.set("AverageDamage", average);
    average_damage_breakdown(skill, average_hit, out);
    timing::set_hit_time(skill, db, cfg, out);
    let statues = timing::frozen_sweep_timing(env, skill, cfg, out);
    record_total_dps(db, cfg, out);
    let mut branch_stats = pass_speed::branch_stats((skill, db, cfg), branch, &timing, out);
    if let Some(statues) = statues {
        pass_speed::frozen_sweep(statues, out, &mut branch_stats);
    }
    PassResult {
        timing,
        exerted,
        branch_stats,
    }
}

/// Sets the pool that pays the mana cost.
fn record_payable_pool(env: &Env<'_>, out: &mut Poe1CalcOutput) {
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
}

/// Sets the condition that the accuracy rating of the hand is higher than maximum life.
fn compare_accuracy_to_life(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &mut ModDB<'_>,
    out: &Poe1CalcOutput,
) {
    let accuracy = out.stats.get("Accuracy").copied().unwrap_or(0.0);
    let life = env.db.state.stats.get("Life").copied().unwrap_or(0.0);
    let condition = if skill.is_off_hand() {
        "OffHandAccRatingHigherThanMaxLife"
    } else {
        "MainHandAccRatingHigherThanMaxLife"
    };
    db.state.set_condition(condition, accuracy > life);
}

/// Sets `TotalDPS` from the average damage and the hits per second (`CalcOffence.lua:3851`).
pub(super) fn record_total_dps(db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    let multiplier = timing::dps_multiplier(db, cfg) * quantity_multiplier(db, cfg, out);
    let hits = out.stat("AverageDamage") * timing::hit_rate(out);
    out.set("TotalDPS", hits * multiplier);
}

/// Sets `TotalDPS` of a weapon pass of a dual wielded attack, with the hit rate of the attack
/// (`globalOutput.HitSpeed or globalOutput.Speed`, `CalcOffence.lua:3850`).
pub(super) fn record_pass_dps(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &Poe1CalcOutput,
    pass: &mut Poe1CalcOutput,
) {
    let quantity = db.sum(ModType::Base, &["QuantityMultiplier"], cfg).max(1.0);
    let multiplier = timing::dps_multiplier(db, cfg) * quantity;
    let hits = pass.stat("AverageDamage") * timing::hit_rate(out);
    pass.set("TotalDPS", hits * multiplier);
}

/// Sets the uses per second of a skill that the player uses, throws as a trap or a mine, or that
/// another skill triggers. Returns it, with the branch that found it.
fn record_speed(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    (db, cfg): (&ModDB<'_>, &EvalConfig),
    (action_speed, totem_action): (f64, Option<f64>),
    timing: &timing::Timing,
    out: &mut Poe1CalcOutput,
) -> (f64, SpeedBranch) {
    let mut cast_rate = None;
    let mut branch = SpeedBranch::Fixed;
    let thrown = timing::traps::throw_time(env, skill, db, cfg, action_speed, out);
    let (skill_speed, time) = if let Some(thrown) = thrown {
        let time = thrown.max(timing.cooldown.unwrap_or(0.0));
        (1.0 / time, time)
    } else if let Some((speed, time)) = timing::triggers::triggered_speed(db, cfg) {
        out.set("TriggerTime", time);
        branch = SpeedBranch::Triggered(time);
        (speed, time)
    } else {
        let (speed, rate) = speed(db, skill, cfg, action_speed, totem_action, timing);
        let time = if speed == 0.0 { 0.0 } else { 1.0 / speed };
        if let Some(rate) = rate {
            timing::totems::apply_fire_once(skill, db, cfg, rate, out);
            branch = SpeedBranch::General(rate, totem_action);
            let rates = (action_speed, totem_action, rate);
            speed_breakdown(skill, (db, cfg), rates, timing, (speed, time), out);
        }
        if let Some(totem) = totem_action {
            out.set("TotemActionSpeed", totem);
        }
        cast_rate = rate;
        (speed, time)
    };
    out.set("Speed", skill_speed);
    // A spell that never triggers has an infinite time, which the outputs do not keep.
    let never_attacks = skill.is_attack() && skill_speed == 0.0;
    out.set("Time", if never_attacks { 0.0 } else { time });
    if let Some(rate) = cast_rate.filter(|_| !skill.is_attack()) {
        out.set("CastRate", rate);
    }
    (skill_speed, branch)
}

/// `breakdown.Speed` and `breakdown.Time` of a skill that the player uses.
fn speed_breakdown(
    skill: &MainSkill<'_>,
    (db, cfg): (&ModDB<'_>, &EvalConfig),
    (action_speed, totem_action, cast_rate): (f64, Option<f64>, f64),
    timing: &timing::Timing,
    (speed, time): (f64, f64),
    out: &mut Poe1CalcOutput,
) {
    let Some(b) = out.breakdown() else {
        return;
    };
    let self_cast = !skill.is_ground_skill() && !skill.has_type("Triggered");
    let action = if self_cast {
        action_speed
    } else {
        totem_action.unwrap_or(1.0)
    };
    let steps = breakdown::SpeedSteps {
        base_time: skill.base_time(db, cfg),
        inc: db.sum(ModType::Inc, &["Speed"], cfg),
        more: db.more(&["Speed"], cfg),
        action,
        cast_rate,
        cooldown: timing.cooldown.filter(|cooldown| *cooldown > 0.0),
        repeats: timing.repeats,
        speed,
        time,
        attack_time_mod: modifier(db, cfg, &["SkillAttackTime"]),
    };
    breakdown::speed(b, &steps);
}

/// `breakdown.AverageDamage` of one pass.
fn average_damage_breakdown(skill: &MainSkill<'_>, average_hit: f64, out: &mut Poe1CalcOutput) {
    let (hit_chance, average) = (out.stat("HitChance"), out.stat("AverageDamage"));
    let Some(b) = out.breakdown() else {
        return;
    };
    let label = match (skill.is_attack(), skill.is_off_hand()) {
        (false, _) => "Skill",
        (true, false) => "Main Hand",
        (true, true) => "Off Hand",
    };
    damage_breakdown::average_damage(b, label, (average_hit, hit_chance, average));
}

/// Breakdowns of the critical strikes of one pass.
fn crit_breakdowns(crit: &Crit, out: &mut Poe1CalcOutput) {
    let Some(b) = out.breakdown() else {
        return;
    };
    crit_breakdown::chance(b, &crit.steps);
    if let Some((added, enemy_inc, extra)) = crit.enemy_extra {
        crit_breakdown::multiplier(b, added, enemy_inc, extra);
    }
    if let (Some(rolls), Some(bifurcates)) = (crit.bifurcate_rolls, crit.bifurcates) {
        crit_breakdown::bifurcates(b, rolls, crit.chance, bifurcates);
    }
    let chance = crit.chance / 100.0;
    let effect = 1.0 - chance + chance * crit.multiplier;
    crit_breakdown::effect(b, crit.chance, crit.multiplier, effect);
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
