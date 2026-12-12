//! Stats of the speed loop that upstream sets for the hit pass of an attack only in some branches
//! (`CalcOffence.lua:2208-2519`). The skill output has its own values of them.

use pob_core::mod_db::{EvalConfig, ModStore};

use super::super::super::skill::MainSkill;
use super::super::super::timing::Timing;
use crate::calc::modlib::{skill_data_flag, skill_data_num};
use crate::calc::output::Poe1CalcOutput;

/// The stats of [`stats`]. The hand tables take them from there, not from the output of the pass.
pub(in crate::calc::offence) const BRANCH_STATS: [&str; 9] = [
    "AverageBurstHits",
    "BrandTicks",
    "CastRate",
    "Cooldown",
    "HitSpeed",
    "HitTime",
    "Repeats",
    "TotemActionSpeed",
    "TriggerTime",
];

/// How a pass finds its speed.
#[derive(Clone, Copy)]
pub(in crate::calc::offence::hit) enum SpeedBranch {
    /// A fixed time, a skill without a use time, or a trap or mine throw.
    Fixed,
    /// The time of a trigger.
    Triggered(f64),
    /// The speed of the skill and its modifiers: the cast rate and the action speed of a totem.
    General(f64, Option<f64>),
}

/// Returns the stats of a pass that upstream sets only in some branches. `time` is the time of
/// one use of the pass.
pub(in crate::calc::offence::hit) fn stats(
    (skill, db, cfg): (&MainSkill<'_>, &dyn ModStore, &EvalConfig),
    branch: SpeedBranch,
    timing: &Timing,
    time: f64,
    out: &Poe1CalcOutput,
) -> Poe1CalcOutput {
    let mut stats = Poe1CalcOutput::default();
    if let Some(hits) = skill_data_num(db, cfg, "averageBurstHits") {
        stats.set("AverageBurstHits", hits);
    }
    let mut cooldown = None;
    match branch {
        SpeedBranch::Fixed => {}
        SpeedBranch::Triggered(time) => stats.set("TriggerTime", time),
        SpeedBranch::General(cast_rate, totem) => {
            stats.set("Repeats", timing.repeats);
            stats.set("CastRate", cast_rate);
            if let Some(totem) = totem {
                stats.set("TotemActionSpeed", totem);
                if skill_data_flag(db, cfg, "totemFireOnce") {
                    let hit_time = 1.0 / cast_rate + out.stat("TotemPlacementTime");
                    stats.set("HitTime", hit_time);
                    stats.set("HitSpeed", 1.0 / hit_time);
                }
            }
            cooldown = timing.cooldown;
            if let Some(cooldown) = cooldown {
                stats.set("Cooldown", cooldown);
            }
        }
    }
    if !skill_data_flag(db, cfg, "triggeredOnDeath") {
        record_hit_time((skill, db, cfg), time, cooldown, out, &mut stats);
    }
    stats
}

/// Sets the time between the hits of a skill with a hit time (`CalcOffence.lua:2501-2517`).
fn record_hit_time(
    (skill, db, cfg): (&MainSkill<'_>, &dyn ModStore, &EvalConfig),
    time: f64,
    cooldown: Option<f64>,
    out: &Poe1CalcOutput,
    stats: &mut Poe1CalcOutput,
) {
    if let Some(hit_time) = skill_data_num(db, cfg, "hitTimeOverride") {
        stats.set("HitTime", hit_time);
        stats.set("HitSpeed", 1.0 / hit_time);
        let brand = skill.has_type("Brand")
            && !db.flag(&["UnlimitedBrandDuration"], &EvalConfig::default());
        if brand {
            stats.set("BrandTicks", (out.stat("Duration") / hit_time).floor());
        }
    } else if let Some(multiplier) = skill_data_num(db, cfg, "hitTimeMultiplier") {
        let hit_time = time * multiplier;
        let interval = match cooldown {
            Some(cooldown) if skill_data_flag(db, cfg, "triggered") => hit_time.max(cooldown),
            Some(cooldown) => hit_time + cooldown,
            None => hit_time,
        };
        stats.set("HitTime", hit_time);
        stats.set("HitSpeed", 1.0 / interval);
    }
}
