//! Skills that keep the highest number of stages that their rate allows.

use super::SkillFunc;
use crate::calc::offence::timing;
use pob_core::mod_db::{ModStore, ModType};

/// Stages of Scorching Ray after the first one.
const SCORCHING_RAY_STAGES: f64 = 7.0;
/// Highest number of stages of Penance Brand of Dissipation after the first one.
const PENANCE_BRAND_STAGES: f64 = 19.0;

/// Sets the stages of a skill part that shows its maximum sustainable stages.
pub(super) fn set_sustainable(func: &mut SkillFunc<'_, '_>) {
    if func.part() != 2 {
        return;
    }
    let id = func.id().to_owned();
    let duration = func.out.stat("Duration");
    let stages = match id.as_str() {
        "Blight" | "BlightAltX" | "BlightAltY" => {
            let used = (func.out.stat("Speed") * duration).floor();
            used.min(func.base("BlightBaseMaxStages")) - 1.0
        }
        "PenanceBrandAltX" => {
            let activations = (duration / func.data("hitTimeOverride")).floor();
            (activations - 1.0).clamp(0.0, PENANCE_BRAND_STAGES)
        }
        "ScorchingRay" | "ScorchingRayAltX" => SCORCHING_RAY_STAGES,
        "EarthquakeAltX" => {
            let ticks = (duration * 10.0).floor();
            func.add("Multiplier:100msEarthquakeDuration", ModType::Base, ticks);
            timing::update_area(func.skill, func.db, func.cfg, func.out);
            return;
        }
        _ => return,
    };
    let name = func.skill.skill.name.replace(' ', "");
    let multiplier = format!("Multiplier:{name}StageAfterFirst");
    func.add(&multiplier, ModType::Base, stages);
    if id == "PenanceBrandAltX" {
        timing::update_area(func.skill, func.db, func.cfg, func.out);
    }
}

/// Sets the number of fuses and the explosion rate of Explosive Arrow.
pub(super) fn explosive_arrow(func: &mut SkillFunc<'_, '_>) {
    let part = func.part();
    if !matches!(part, 1 | 2) {
        return;
    }
    let duration = timing::raw_duration(func.env, func.db, func.cfg);
    let limit = func.base("ExplosiveArrowMaxFuseCount");
    let sequential = func.has_sequential_projectiles();
    if sequential {
        // The projectiles of a Barrage add fuses, but do not multiply the explosion.
        let count = func.base("ProjectileCount");
        func.scale_dps(1.0 / count);
    }
    let mut rate = func.out.stat("HitChance") / 100.0
        * func.out.stat("Speed")
        * timing::dps_multiplier(func.db, func.cfg);
    if sequential {
        rate *= func.base("ProjectileCount");
    }
    if func.skill.has_flag("totem") {
        let limit = func.db.sum(
            ModType::Base,
            &["ActiveTotemLimit", "ActiveBallistaLimit"],
            func.cfg,
        );
        let summoned = func.env.db.state.stats.get("TotemsSummoned").copied();
        rate *= summoned.unwrap_or(limit);
    }
    let configured = func.multiplier("ExplosiveArrowStage");
    let time = if part == 2 || configured >= limit {
        duration.min(limit / rate)
    } else {
        duration
    };
    if part == 2 {
        let fuses = ((rate * duration).floor() + 1.0).min(limit);
        func.add("Multiplier:ExplosiveArrowStage", ModType::Base, fuses);
        func.add(
            "Multiplier:ExplosiveArrowStageAfterFirst",
            ModType::Base,
            fuses - 1.0,
        );
        func.out.set("MaxExplosiveArrowFuseCalculated", fuses);
    }
    func.set("hitTimeOverride", time);
}
