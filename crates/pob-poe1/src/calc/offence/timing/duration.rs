//! Skill durations and uptimes (`CalcOffence.lua`, "Skill duration" and "Skill uptime").

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::{SERVER_TICK_RATE, debuff_duration_mult, tick_round};
use crate::calc::modlib::{modifier, skill_data_flag, skill_data_num};
use crate::calc::offence::skill::MainSkill;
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
pub(in crate::calc::offence) fn raw_duration(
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
    let mine = skill_data_flag(db, cfg, "mineDurationAppliesToSkill");
    let scale = |names: &[&str]| {
        let mut names = names.to_vec();
        names.extend(mine.then_some("MineDuration"));
        modifier(db, cfg, &names).max(0.0)
    };
    for duration in DURATIONS {
        let names = ["Duration", duration.modifier];
        let multiplier = scale(&names);
        if duration.output == "Duration" {
            out.set("DurationMod", multiplier);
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
        out.set(duration.output, tick_round(base * multiplier * debuff));
    }
    for (output, data) in [
        ("AuraDuration", "auraDuration"),
        ("ReserveDuration", "reserveDuration"),
    ] {
        if let Some(base) = skill_data_num(db, cfg, data).filter(|base| *base > 0.0) {
            let multiplier = modifier(db, cfg, &["Duration"]).max(0.0);
            out.set(output, tick_round(base * multiplier));
        }
    }
    if let Some(base) = skill.level.and_then(|level| level.soul_prevention_duration) {
        let mut names = vec!["SoulGainPreventionDuration"];
        let extended = skill_data_flag(db, cfg, "skillEffectAppliesToSoulGainPrevention");
        names.extend(extended.then_some("Duration"));
        let duration = tick_round(base * scale(&names)).max(1.0 / SERVER_TICK_RATE);
        out.set("SoulGainPreventionDuration", duration);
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
            out.set(
                &format!("{name}Uptime"),
                (duration / cycle).min(1.0) * 100.0,
            );
        }
    }
}
