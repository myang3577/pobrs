//! Skill durations and uptimes (`CalcOffence.lua`, "Skill duration" and "Skill uptime").

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::{debuff_duration_mult, tick_round};
use pob_core::breakdown::lua_format::ne;

use crate::calc::breakdown::calcs::offense::skill_stats as breakdown;
use crate::calc::modlib::{modifier, skill_data_flag, skill_data_num};
use crate::calc::offense::skill::MainSkill;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// A duration of a skill: its output, its skill data, its own modifier, and the skill data flag
/// that makes it the duration of a debuff.
struct SkillDuration {
    output: &'static str,
    data: &'static str,
    modifier: &'static str,
    debuff: &'static str,
}

const DURATIONS: [SkillDuration; 3] = [
    SkillDuration {
        output: "Duration",
        data: "duration",
        modifier: "PrimaryDuration",
        debuff: "debuff",
    },
    SkillDuration {
        output: "DurationSecondary",
        data: "durationSecondary",
        modifier: "SecondaryDuration",
        debuff: "debuffSecondary",
    },
    SkillDuration {
        output: "DurationTertiary",
        data: "durationTertiary",
        modifier: "TertiaryDuration",
        debuff: "debuffTertiary",
    },
];

/// Duration of a skill, not rounded to server ticks (`calcSkillDuration`).
pub(in crate::calc::offense) fn raw_duration(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> f64 {
    let names = ["Duration", "PrimaryDuration"];
    let base =
        skill_data_num(db, cfg, "duration").unwrap_or(0.0) + db.sum(ModType::Base, &names, cfg);
    let duration = base * modifier(db, cfg, &names).max(0.0);
    if skill_data_flag(db, cfg, "debuff") {
        duration * debuff_duration_mult(env, cfg)
    } else {
        duration
    }
}

/// Sets the durations of a skill.
pub(super) fn calculate(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let tick_rate = env.constants.misc.server_tick_rate;
    let mine = skill_data_flag(db, cfg, "mineDurationAppliesToSkill");
    let with_mine = |names: &[&'static str]| {
        let mut names = names.to_vec();
        names.extend(mine.then_some("MineDuration"));
        names
    };
    let scale = |names: &[&'static str]| modifier(db, cfg, &with_mine(names)).max(0.0);
    for (index, duration) in DURATIONS.iter().enumerate() {
        let names = ["Duration", duration.modifier];
        let multiplier = scale(&names);
        if index == 0 {
            out.set("DurationMod", multiplier);
            primary_mod_breakdown(db, cfg, &with_mine(&names), out);
        }
        let base = skill_data_num(db, cfg, duration.data).unwrap_or(0.0)
            + db.sum(ModType::Base, &names, cfg);
        if base <= 0.0 {
            continue;
        }
        let debuff = if skill_data_flag(db, cfg, duration.debuff) {
            debuff_duration_mult(env, cfg)
        } else {
            1.0
        };
        let total = tick_round(base * multiplier * debuff, tick_rate);
        out.set(duration.output, total);
        if ne(total, base) {
            let shown = Breakdown {
                base,
                modifier: multiplier,
                debuff,
                total,
            };
            duration_breakdown(
                (db, cfg),
                (index, duration),
                &with_mine(&names),
                &shown,
                out,
            );
        }
    }
    for (output, data) in [
        ("AuraDuration", "auraDuration"),
        ("ReserveDuration", "reserveDuration"),
    ] {
        if let Some(base) = skill_data_num(db, cfg, data).filter(|base| *base > 0.0) {
            let multiplier = modifier(db, cfg, &["Duration"]).max(0.0);
            let total = tick_round(base * multiplier, tick_rate);
            out.set(output, total);
            simple_breakdown(output, (base, multiplier, total), out);
        }
    }
    if let Some(base) = skill.level.and_then(|level| level.soul_prevention_duration) {
        let mut names = vec!["SoulGainPreventionDuration"];
        let extended = skill_data_flag(db, cfg, "skillEffectAppliesToSoulGainPrevention");
        names.extend(extended.then_some("Duration"));
        let multiplier = scale(&names);
        let duration = tick_round(base * multiplier, tick_rate).max(1.0 / tick_rate);
        out.set("SoulGainPreventionDuration", duration);
        simple_breakdown(
            "SoulGainPreventionDuration",
            (base, multiplier, duration),
            out,
        );
    }
}

/// A duration that the breakdowns show.
struct Breakdown {
    base: f64,
    modifier: f64,
    debuff: f64,
    total: f64,
}

/// `breakdown.DurationMod` (`CalcOffence.lua:1504-1509`).
fn primary_mod_breakdown(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    names: &[&str],
    out: &mut Poe1CalcOutput,
) {
    let Some(b) = out.skill_breakdown() else {
        return;
    };
    breakdown::set_mod(b, "DurationMod", (db, cfg), names);
    if skill_data_num(db, cfg, "durationSecondary").is_some() {
        breakdown::label_mod(b, "DurationMod", "Primary duration:");
    }
}

/// The breakdowns of the primary, secondary, or tertiary duration (`CalcOffence.lua:1516-1584`).
fn duration_breakdown(
    (db, cfg): (&dyn ModStore, &EvalConfig),
    (index, duration): (usize, &SkillDuration),
    names: &[&str],
    shown: &Breakdown,
    out: &mut Poe1CalcOutput,
) {
    // Upstream shows the modifier of each duration when the primary modifier is not 1.
    let primary_mod = out.stat("DurationMod");
    let Some(b) = out.skill_breakdown() else {
        return;
    };
    let labels = [None, Some("Secondary"), Some("Tertiary")];
    if let Some(label) = labels[index] {
        let name = format!("{label}DurationMod");
        breakdown::set_mod(b, &name, (db, cfg), names);
        breakdown::label_mod(b, &name, &format!("{label} duration:"));
    }
    let lines = breakdown::Duration {
        base: shown.base,
        modifier: ne(primary_mod, 1.0).then_some(shown.modifier),
        debuff: Some(shown.debuff),
        debuff_first: false,
        total: shown.total,
    };
    breakdown::duration(b, duration.output, &lines);
}

/// The breakdown of a duration with its modifier (`CalcOffence.lua:1586-1626`).
fn simple_breakdown(
    name: &str,
    (base, modifier, total): (f64, f64, f64),
    out: &mut Poe1CalcOutput,
) {
    if let Some(b) = out.skill_breakdown().filter(|_| ne(total, base)) {
        let lines = breakdown::Duration {
            base,
            modifier: Some(modifier),
            debuff: None,
            debuff_first: false,
            total,
        };
        breakdown::duration(b, name, &lines);
    }
}

/// Sets the share of time that the durations of a skill with a cooldown are active.
pub(super) fn set_uptimes(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let cooldown = out.stat("Cooldown");
    if skill.has_type("Vaal") || cooldown == 0.0 {
        return;
    }
    let waits = db.flag(&["NoCooldownRecoveryInDuration"], cfg);
    for name in [
        "Duration",
        "DurationSecondary",
        "DurationTertiary",
        "AuraDuration",
    ] {
        let duration = out.stat(name);
        if duration != 0.0 {
            let cycle = if waits { cooldown + duration } else { cooldown };
            let uptime = (duration / cycle).min(1.0) * 100.0;
            let name = format!("{name}Uptime");
            out.set(&name, uptime);
            if let Some(b) = out.skill_breakdown() {
                pob_core::breakdown::offense::uptime(b, &name, (duration, cooldown, waits), uptime);
            }
        }
    }
}
