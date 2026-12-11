//! Skills that hit at their own rate (`hitTimeOverride` and `hitTimeMultiplier`).

use super::SkillFunc;
use crate::calc::modlib::modifier;

/// Time that the first stage of Incinerate takes, relative to the other stages.
const INCINERATE_FIRST_STAGE: f64 = 0.5825;

/// Sets the hit time. Returns false for a skill without such a rule.
pub(super) fn apply(func: &mut SkillFunc<'_, '_>) -> bool {
    let id = func.id().to_owned();
    if let Some(seconds) = interval(func, &id) {
        func.set("hitTimeOverride", seconds);
        return true;
    }
    if let Some(stages) = channel_stages(func, &id) {
        func.set("hitTimeMultiplier", stages);
        return true;
    }
    false
}

/// Seconds between two hits, for a skill that does not hit at its cast or attack rate.
fn interval(func: &SkillFunc<'_, '_>, id: &str) -> Option<f64> {
    let part = func.part();
    let faster = |names: &[&str]| 1.0 + func.inc(names);
    let repeat = func.data("repeatFrequency");
    let seconds = match id {
        "StaticStrike" if part == 2 => repeat / faster(&["StaticStrikeFrequency"]),
        "BladeVortex" => {
            let blades = func.multiplier("BladeVortexBlade");
            func.data("hitFrequency") / (1.0 + blades * func.data("hitFrequencyPerBlade"))
        }
        "VaalBladeVortex" => {
            let blades = func.data("VaalBladeVortexBlade");
            func.data("hitFrequency") / (1.0 + blades * func.data("hitFrequencyPerBlade"))
        }
        "BladefallAltZ" => {
            func.data("hitFrequency") / (1.0 + func.data("incVolleyFrequency") / 100.0)
        }
        "Cremation" | "CremationAltX" if part == 1 => cremation(func),
        "CremationAltY" => cremation(func),
        "Tornado" => func.data_opt("damageInterval")?,
        "GalvanicField" | "GalvanicFieldAltX" => repeat,
        "Hydrosphere" if (1..=3).contains(&part) => repeat / faster(&["HydroSphereFrequency"]),
        "HeraldOfThunder" => repeat / faster(&["HeraldStormFrequency"]),
        "HeraldOfTheBreach" => repeat / faster(&["PulseFrequencyPerPressure"]),
        "VoidSphere" | "VoidSphereAltX" => repeat / faster(&["VoidSphereFrequency"]),
        "OrbOfStorms" => func.data("hitFrequency") / modifier(func.db, func.cfg, &["Speed"]),
        "WinterOrb" => repeat / faster(&["HitRate", "Speed"]) / func.more("HitRate"),
        "Vortex" | "VortexAltX" | "LightningBolt" => func.out.stats.get("Cooldown").copied()?,
        _ => return None,
    };
    Some(seconds)
}

fn cremation(func: &SkillFunc<'_, '_>) -> f64 {
    func.data("cremationFireRate") / (1.0 + func.data("cremationFireRateIncrease"))
}

/// Number of uses that a channelled skill needs for one hit.
fn channel_stages(func: &SkillFunc<'_, '_>, id: &str) -> Option<f64> {
    let stage = |name: &str| func.multiplier(&format!("{name}Stage"));
    let part_two = func.part() == 2;
    let flameblast =
        |name: &str| (stage(name) - func.multiplier("FlameblastMinimumStage")).max(1.0);
    let incinerate = |name: &str| {
        let stages = stage(name) - func.multiplier("IncinerateMinimumStage");
        (stages - (1.0 - INCINERATE_FIRST_STAGE)).max(INCINERATE_FIRST_STAGE)
    };
    let stages = match id {
        // The first stage takes half the time of the other stages.
        "ScourgeArrow" => (stage("ScourgeArrow") - 0.5).max(0.5),
        "DivineIre" if part_two => stage("DivineIre"),
        "DivineIreAltX" if part_two => stage("DivineIreofHolyLightning"),
        "DivineIreAltY" => stage("DivineIreofDisintegration"),
        "Flameblast" => flameblast("Flameblast"),
        "FlameblastAltX" => flameblast("FlameblastofCelerity"),
        "FlameblastAltY" => flameblast("FlameblastofContraction"),
        "Incinerate" if part_two => incinerate("Incinerate"),
        "IncinerateAltX" if part_two => incinerate("IncinerateofExpanse"),
        "IncinerateAltY" if part_two => incinerate("IncinerateofVenting"),
        _ => return None,
    };
    Some(stages)
}
