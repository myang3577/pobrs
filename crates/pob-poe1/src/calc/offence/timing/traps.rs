//! Throwing speed of traps and mines (`CalcOffence.lua:1264-1415`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::skill::MainSkill;
use super::area::{area_mod, calc_radius};
use super::{SERVER_TICK_RATE, calc_cooldown, cooldown_recovery, tick_round};
use crate::calc::modlib::{modifier, skill_data_num, value};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const TRIGGER_RADIUS_BASE: f64 = 10.0;
const DETONATION_RADIUS_BASE: f64 = 60.0;
const AURA_RADIUS_BASE: f64 = 35.0;
/// Throwing mines takes this much longer for each additional mine thrown.
const EXTRA_THROW_TIME: f64 = 0.1;

/// Throws per second, without a limit.
fn throw_speed(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    (time, skill_time, speed): (&str, &str, &str),
    action_speed: f64,
) -> f64 {
    let mut base = 1.0 / db.sum(ModType::Base, &[time], cfg);
    let time_mod = modifier(db, cfg, &[skill_time]);
    if time_mod > 0.0 {
        base /= time_mod;
    }
    base * modifier(db, cfg, &[speed]) * action_speed
}

/// Number of traps or mines of one throw. Skills with a cooldown throw one.
fn throw_count(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    name: &str,
) -> f64 {
    let count = if has_cooldown(skill, db, cfg) {
        1.0
    } else {
        value(db, cfg, name)
    };
    env.db
        .override_val(&[name], &EvalConfig::default())
        .and_then(|v| v.as_number())
        .unwrap_or(count)
}

/// Cooldown of a trap or mine skill, without modifiers.
fn base_cooldown(skill: &MainSkill<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> Option<f64> {
    skill_data_num(db, cfg, "trapCooldown")
        .or_else(|| skill_data_num(db, cfg, "cooldown"))
        .or_else(|| skill.level.and_then(|l| l.cooldown))
}

pub(in super::super) fn has_cooldown(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> bool {
    base_cooldown(skill, db, cfg).is_some()
}

/// Cooldown of a trap skill (`TrapCooldown`).
pub(super) fn trap_cooldown(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> Option<f64> {
    match base_cooldown(skill, db, cfg) {
        Some(base) => {
            let replaced = db
                .override_val(&["CooldownRecovery"], cfg)
                .and_then(|v| v.as_number());
            Some(tick_round(
                replaced.unwrap_or_else(|| base / cooldown_recovery(db, cfg)),
            ))
        }
        None => calc_cooldown(skill, db, cfg),
    }
}

/// Radius outputs of an area that modifiers change.
fn record_radius(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    (stat, output, base): (&str, &str, f64),
    out: &mut Poe1CalcOutput,
) {
    let inc = 1.0 + db.sum(ModType::Inc, &[stat], cfg) / 100.0;
    let radius = calc_radius(base, area_mod(inc, db.more(&[stat], cfg)), 1.0);
    out.set(output, radius);
    out.set(&format!("{output}Metre"), radius / 10.0);
}

/// Sets the trap and mine outputs. Returns the time that one trap or mine takes
/// (`timeOverride`), or `None` for other skills.
pub(in super::super) fn throw_time(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    action_speed: f64,
    out: &mut Poe1CalcOutput,
) -> Option<f64> {
    let trap = skill
        .has_type("Trapped")
        .then(|| trap_time(env, skill, db, cfg, action_speed, out));
    if !skill.has_type("RemoteMined") {
        return trap;
    }
    let mine = mine_time(env, skill, db, cfg, action_speed, out);
    // A mine throws the traps.
    Some(if trap.is_some() {
        mine / out.stat("TrapThrowCount")
    } else {
        mine
    })
}

fn trap_time(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    action_speed: f64,
    out: &mut Poe1CalcOutput,
) -> f64 {
    let names = (
        "TrapThrowingTime",
        "SkillTrapThrowingTime",
        "TrapThrowingSpeed",
    );
    let speed = throw_speed(db, cfg, names, action_speed).min(SERVER_TICK_RATE);
    let count = throw_count(env, skill, db, cfg, "TrapThrowCount");
    out.set("TrapThrowCount", count);
    out.set("TrapThrowingSpeed", speed);
    out.set("TrapThrowingTime", 1.0 / speed);
    let radius = (
        "TrapTriggerAreaOfEffect",
        "TrapTriggerRadius",
        TRIGGER_RADIUS_BASE,
    );
    record_radius(db, cfg, radius, out);
    1.0 / speed / count
}

fn mine_time(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    action_speed: f64,
    out: &mut Poe1CalcOutput,
) -> f64 {
    let names = ("MineLayingTime", "SkillMineThrowingTime", "MineLayingSpeed");
    let mut speed = throw_speed(db, cfg, names, action_speed);
    let count = throw_count(env, skill, db, cfg, "MineThrowCount");
    out.set("MineThrowCount", count);
    if count >= 1.0 {
        speed /= 1.0 + (count - 1.0) * EXTRA_THROW_TIME;
    }
    let speed = speed.min(SERVER_TICK_RATE);
    out.set("MineLayingSpeed", speed);
    out.set("MineLayingTime", 1.0 / speed);
    let radius = (
        "MineDetonationAreaOfEffect",
        "MineDetonationRadius",
        DETONATION_RADIUS_BASE,
    );
    record_radius(db, cfg, radius, out);
    if skill.has_type("Aura") {
        let aura = calc_radius(AURA_RADIUS_BASE, out.stat("AreaOfEffectMod"), 1.0);
        out.set("MineAuraRadius", aura);
        out.set("MineAuraRadiusMetre", aura / 10.0);
    }
    1.0 / speed / count
}
