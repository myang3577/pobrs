//! Duration of skills.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::skill::MainSkill;
use super::{debuff_duration_mult, tick_round};
use crate::calc::modlib::{modifier, skill_data_flag, skill_data_num};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Sets the duration outputs of a skill.
pub(super) fn calculate(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    out.set("DurationMod", duration_modifier(db, cfg));
    if duration_base(db, cfg) > 0.0 {
        out.set("Duration", tick_round(skill_duration(env, db, cfg)));
    }
}

/// Sets the part of the time that the effects of a skill with a cooldown are active. Upstream does
/// not know how fast Vaal skills gain souls.
pub(super) fn record_uptimes(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let cooldown = out.stat("Cooldown");
    if skill.has_type("Vaal") || cooldown == 0.0 {
        return;
    }
    for name in [
        "Duration",
        "DurationSecondary",
        "DurationTertiary",
        "AuraDuration",
    ] {
        let duration = out.stat(name);
        let cycle = if db.flag(&["NoCooldownRecoveryInDuration"], cfg) {
            cooldown + duration
        } else {
            cooldown
        };
        if duration != 0.0 {
            let uptime = (duration / cycle).min(1.0) * 100.0;
            out.set(&format!("{name}Uptime"), uptime);
        }
    }
}

fn duration_base(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    skill_data_num(db, cfg, "duration").unwrap_or(0.0)
        + db.sum(ModType::Base, &["Duration", "PrimaryDuration"], cfg)
}

fn duration_modifier(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    modifier(db, cfg, &["Duration", "PrimaryDuration"]).max(0.0)
}

/// Duration of a skill, before it rounds up to server ticks (`calcSkillDuration`).
pub(super) fn skill_duration(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let duration = duration_base(db, cfg) * duration_modifier(db, cfg);
    if skill_data_flag(db, cfg, "debuff") {
        duration * debuff_duration_mult(env, cfg)
    } else {
        duration
    }
}
