//! Speed, accuracy, critical strikes, and damage for one hit pass.

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

use super::super::crit::{Crit, crit};
use super::super::skill::MainSkill;
use super::super::skill_funcs::{self, SkillFunc};
use super::super::timing::trauma::TraumaRates;
use super::super::{costs, damage, skill_misc, timing};
use super::breakdown::SkillStage;
use crate::calc::modlib::{self, hit_chance, modifier, round, skill_data_flag};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

pub(in crate::calc::offence) const SERVER_TICK_RATE: f64 = 1.0 / 0.033;

pub(in crate::calc::offence) fn speed(
    db: &dyn ModStore,
    skill: &MainSkill<'_>,
    cfg: &EvalConfig,
    action: f64,
    totem_action: Option<f64>,
    timing: &timing::Timing,
) -> (f64, f64, f64) {
    let (cooldown, repeats) = (timing.cooldown, timing.repeats);
    if skill_data_flag(db, cfg, "fixedCastTime") {
        let time = skill.skill.cast_time.unwrap_or(1.0);
        return (1.0 / time, time, 1.0 / time);
    }
    let inc = db.sum(ModType::Inc, &["Speed"], cfg);
    let more = db.more(&["Speed"], cfg);
    let rate = round((1.0 + inc / 100.0) * more * 100.0) / 100.0;
    let base_time = skill.base_time(db, cfg);
    if base_time <= 0.0 {
        return (0.0, 0.0, 0.0);
    }
    let raw_rate = 1.0
        / (base_time / rate + db.sum(ModType::Base, &["TotalAttackTime", "TotalCastTime"], cfg));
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
    let time = if final_speed == 0.0 {
        0.0
    } else {
        1.0 / final_speed
    };
    (final_speed, time, cast_rate)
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
    let always_hits = !skill.is_attack()
        || db.flag(&["CannotBeEvaded"], cfg)
        || skill_data_flag(db, cfg, "cannotBeEvaded")
        || env.enemy_db.flag(&["CannotEvade"], &EvalConfig::default());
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
    let block = env.enemy_db.sum(ModType::Base, &["BlockChance"], cfg);
    let enemy_block =
        (block.min(100.0) - db.sum(ModType::Base, &["reduceEnemyBlock"], cfg)).max(0.0);
    if !skill.is_attack() {
        out.set("enemyBlockChance", enemy_block);
        if enemy_block > 0.0 {
            out.set_flag("enemyHasSpellBlock", true);
        }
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

/// Speed, hit chance, critical strikes, and average damage of one weapon pass. Sets `TotalDPS`.
pub(in crate::calc::offence) fn hit_pass(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
    capture: &mut impl FnMut(SkillStage<'_>, &MainSkill<'_>, &ModDB<'_>, &EvalConfig),
) -> timing::Timing {
    let action_speed = out.stat("ActionSpeedMod").max(f64::EPSILON);
    run_skill_func(skill_funcs::pre_skill_type, env, skill, db, cfg, out);
    let timing = timing::calculate(env, skill, db, cfg, out);
    skill_misc::calc_projectiles_and_chains(env, skill, db, cfg, out);
    run_skill_func(skill_funcs::before_speed, env, skill, db, cfg, out);
    let totem_action = timing::totems::calculate(env, skill, db, cfg, action_speed, out);
    let accuracy = hit(db, skill, env, cfg, out);
    let rates = TraumaRates {
        base_time: skill.base_time(db, cfg),
        action_speed,
        repeats: timing.repeats,
        dual_wield: skill.is_off_hand() || skill.off_hand_pass(env).is_some(),
    };
    timing::trauma::apply(db, cfg, &rates, out);
    capture(SkillStage::Speed, skill, db, cfg);
    let (skill_speed, time, cast_rate) = speed(db, skill, cfg, action_speed, totem_action, &timing);
    let (skill_speed, time) = timing::mine_time(skill, db, cfg, action_speed, timing.cooldown, out)
        .map_or((skill_speed, time), |laid| {
            let time = timing.cooldown.map_or(laid, |cooldown| laid.max(cooldown));
            (1.0 / time, time)
        });
    out.set("Speed", skill_speed);
    out.set("Time", time);
    timing::totems::apply_fire_once(skill, db, cfg, cast_rate, out);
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
    run_skill_func(skill_funcs::pre_damage, env, skill, db, cfg, out);
    let trigger = timing::trigger_rate(env, skill, db, cfg, timing.cooldown, out);
    let skill_speed = trigger.unwrap_or(skill_speed);
    if !skill.is_attack() {
        out.set("CastRate", cast_rate);
    }
    run_skill_func(skill_funcs::after_speed, env, skill, db, cfg, out);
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
    run_skill_func(skill_funcs::post_crit, env, skill, db, cfg, out);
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
    timing::set_hit_time(skill, db, cfg, out);
    timing::frozen_sweep_timing(env, skill, cfg, out);
    let hit_speed = out.stats.get("HitSpeed").copied().unwrap_or(skill_speed);
    out.set(
        "TotalDPS",
        average * hit_speed * timing::dps_multiplier(db, cfg),
    );
    timing
}
