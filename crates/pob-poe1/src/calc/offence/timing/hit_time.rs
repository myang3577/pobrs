//! Skills that hit at another rate than they are used.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::skill::MainSkill;
use crate::calc::modlib::{skill_data_flag, skill_data_num};
use crate::calc::output::Poe1CalcOutput;

/// Skill id of Tornado of Elemental Turbulence.
const TORNADO_SKILL_ID: &str = "TornadoAltY";

/// Fixed hit time and stage count of a skill whose `preDamageFunc` sets `hitTimeOverride`
/// (`act_dex.lua` Tornado of Elemental Turbulence: `damageInterval` and one hit per tornado).
pub(in super::super) struct HitTimeOverride {
    pub(in super::super) hit_time: f64,
    pub(in super::super) stages: f64,
}

/// Returns the hit time override of the main skill. `CalcActiveSkill.lua:686` uses the maximum
/// stage count when the gem has no stage count, which is the only case the build XML parser
/// exposes.
pub(in super::super) fn hit_time_override(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> Option<HitTimeOverride> {
    if skill.skill.id != TORNADO_SKILL_ID {
        let hit_time = skill_data_num(db, cfg, "hitTimeOverride")?;
        return Some(HitTimeOverride {
            hit_time,
            stages: 1.0,
        });
    }
    let hit_time = skill_data_num(db, cfg, "damageInterval").filter(|time| *time > 0.0)?;
    let stages = db.sum(
        ModType::Base,
        &["Multiplier:TornadoofElementalTurbulenceMaxStages"],
        cfg,
    );
    Some(HitTimeOverride {
        hit_time,
        stages: stages.max(1.0),
    })
}

/// Sets `HitTime` and `HitSpeed` of a skill that hits at another rate than it is used
/// (`CalcOffence.lua:2500-2520`).
pub(in super::super) fn record(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    if skill_data_flag(db, cfg, "triggeredOnDeath") {
        return;
    }
    if let Some(over) = hit_time_override(skill, db, cfg) {
        out.set("HitTime", over.hit_time);
        out.set("HitSpeed", 1.0 / over.hit_time);
    } else if let Some(multiplier) = skill_data_num(db, cfg, "hitTimeMultiplier") {
        // A skill that never triggers has no time.
        let time = out.stats.get("Time").copied().unwrap_or(f64::INFINITY);
        let hit_time = time * multiplier;
        let interval = match out.stats.get("Cooldown") {
            Some(cooldown) if skill_data_flag(db, cfg, "triggered") => hit_time.max(*cooldown),
            Some(cooldown) => hit_time + cooldown,
            None => hit_time,
        };
        out.set("HitTime", hit_time);
        out.set("HitSpeed", 1.0 / interval);
    }
}
