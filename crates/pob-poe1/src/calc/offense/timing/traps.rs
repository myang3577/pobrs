//! Throwing speed of traps and mines (`CalcOffence.lua:1264-1415`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::skill::MainSkill;
use super::area::{area_mod, calc_radius, radius_breakpoints};
use super::{calc_cooldown, cooldown_recovery, tick_round};
use crate::calc::breakdown::calcs::offense::area as area_breakdown;
use crate::calc::breakdown::calcs::offense::skill_stats::{self as breakdown, Rate};
use crate::calc::modlib::{modifier, skill_data_num, value};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Throwing mines takes this much longer for each additional mine thrown.
const EXTRA_THROW_TIME: f64 = 0.1;

/// Throws per second, without a limit.
fn throw_speed(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    (time, skill_time, speed): (&str, &str, &str),
    action_speed: f64,
) -> f64 {
    let (base, _) = base_throw_speed(db, cfg, (time, skill_time));
    base * modifier(db, cfg, &[speed]) * action_speed
}

/// Base throws per second, and the modifier of the throwing time.
fn base_throw_speed(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    (time, skill_time): (&str, &str),
) -> (f64, f64) {
    let mut base = 1.0 / db.sum(ModType::Base, &[time], cfg);
    let time_mod = modifier(db, cfg, &[skill_time]);
    if time_mod > 0.0 {
        base /= time_mod;
    }
    (base, time_mod)
}

/// `breakdown.TrapThrowingSpeed` or `breakdown.MineLayingTime`, and the time per throw
/// (`CalcOffence.lua:1286-1303`, `:1380-1399`).
fn throw_breakdowns(
    (db, cfg): (&dyn ModStore, &EvalConfig),
    (time, skill_time, speed_name): (&str, &str, &str),
    (rate_name, time_name): (&str, &str),
    (action_speed, extra_throws): (f64, Option<f64>),
    (speed, out): (f64, &mut Poe1CalcOutput),
) {
    let Some(b) = out.skill_breakdown() else {
        return;
    };
    let (base, time_mod) = base_throw_speed(db, cfg, (time, skill_time));
    let mut factors = vec![
        (
            "increased/reduced throwing speed",
            1.0 + db.sum(ModType::Inc, &[speed_name], cfg) / 100.0,
        ),
        ("more/less throwing speed", db.more(&[speed_name], cfg)),
        ("action speed modifier", action_speed),
    ];
    factors.extend(extra_throws.map(|extra| ("additional mine thrown", extra)));
    let rate = Rate {
        label: "Throwing rate:",
        base: ("base throwing rate", base),
        factors,
        total: speed,
    };
    breakdown::rate(b, rate_name, &rate);
    if time_mod > 0.0 {
        breakdown::throwing_time(b, time_name, (speed, time_mod), 1.0 / speed);
    }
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
    tick_rate: f64,
) -> Option<f64> {
    match base_cooldown(skill, db, cfg) {
        Some(base) => {
            let replaced = db
                .override_val(&["CooldownRecovery"], cfg)
                .and_then(|v| v.as_number());
            Some(tick_round(
                replaced.unwrap_or_else(|| base / cooldown_recovery(db, cfg)),
                tick_rate,
            ))
        }
        None => calc_cooldown(skill, db, cfg, tick_rate),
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
    let more = db.more(&[stat], cfg);
    let modifier = area_mod(inc, more);
    let radius = calc_radius(base, modifier, 1.0);
    out.set(output, radius);
    out.set(&format!("{output}Metre"), radius / 10.0);
    if let Some(b) = out.skill_breakdown() {
        let breakpoints = radius_breakpoints(base, (inc, more), 1.0);
        area_breakdown::radius(
            b,
            output,
            None,
            (base, modifier, radius),
            (breakpoints, 1.0),
        );
    }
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
        .has_flag("trap")
        .then(|| trap_time(env, skill, db, cfg, action_speed, out));
    if !skill.has_flag("mine") {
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
    let speed = throw_speed(db, cfg, names, action_speed).min(env.constants.misc.server_tick_rate);
    let count = throw_count(env, skill, db, cfg, "TrapThrowCount");
    out.set("TrapThrowCount", count);
    out.set("TrapThrowingSpeed", speed);
    out.set("TrapThrowingTime", 1.0 / speed);
    let names_out = ("TrapThrowingSpeed", "TrapThrowingTime");
    throw_breakdowns(
        (db, cfg),
        names,
        names_out,
        (action_speed, None),
        (speed, out),
    );
    let radius = (
        "TrapTriggerAreaOfEffect",
        "TrapTriggerRadius",
        env.constants.misc.trap_trigger_radius_base,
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
    let speed = speed.min(env.constants.misc.server_tick_rate);
    out.set("MineLayingSpeed", speed);
    out.set("MineLayingTime", 1.0 / speed);
    let extra = 1.0 / (1.0 + (count - 1.0) * EXTRA_THROW_TIME);
    let names_out = ("MineLayingTime", "MineThrowingTime");
    throw_breakdowns(
        (db, cfg),
        names,
        names_out,
        (action_speed, Some(extra)),
        (speed, out),
    );
    let radius = (
        "MineDetonationAreaOfEffect",
        "MineDetonationRadius",
        env.constants.misc.mine_detonation_radius_base,
    );
    record_radius(db, cfg, radius, out);
    if skill.has_type("Aura") {
        let base = env.constants.misc.mine_aura_radius_base;
        let modifier = out.stat("AreaOfEffectMod");
        let aura = calc_radius(base, modifier, 1.0);
        out.set("MineAuraRadius", aura);
        out.set("MineAuraRadiusMetre", aura / 10.0);
        if let Some(b) = out.skill_breakdown() {
            let inc = 1.0 + db.sum(ModType::Inc, &["AreaOfEffect"], cfg) / 100.0;
            let breakpoints = radius_breakpoints(base, (inc, db.more(&["AreaOfEffect"], cfg)), 1.0);
            let radii = (base, modifier, aura);
            area_breakdown::radius(b, "MineAuraRadius", None, radii, (breakpoints, 1.0));
        }
    }
    1.0 / speed / count
}
