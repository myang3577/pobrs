//! Skills whose damage scales with the number of projectiles.

use super::SkillFunc;
use crate::calc::offense::timing;
use pob_core::mod_db::{ModTag, ModType};

/// Applies the rule of the skill. Returns false for a skill without such a rule.
pub(super) fn apply(func: &mut SkillFunc<'_, '_>) -> bool {
    let id = func.id().to_owned();
    let part = func.part();
    let count = func.out.stat("ProjectileCount");
    match id.as_str() {
        "Barrage" | "BarrageAltX" | "BlastRain" | "VaalLightningArrow" if part == 2 => {
            func.set("dpsMultiplier", count);
        }
        "AzmeriHydraBarrage" => func.set("dpsMultiplier", count),
        "BlazingSalvo" if part == 2 => func.scale_dps(count),
        "IceSpear" | "IceSpearAltX" if matches!(part, 3 | 4) => func.scale_dps(count),
        "LancingSteel" | "LancingSteelAltX" if part == 2 => lancing_steel(func, count),
        "ShrapnelBallista" | "ShrapnelBallistaAltX" => shrapnel_ballista(func, count),
        "ToxicRain" | "ToxicRainAltX" | "ToxicRainAltY" => {
            let pods = func.data_opt("podOverlapMultiplier").unwrap_or(1.0);
            func.set("dpsMultiplier", pods.min(count));
        }
        "TornadoShot" if part == 2 => tornado_shot(func, count),
        "KineticFusillade" | "KineticFusilladeAltX" if part == 1 => {
            kinetic_fusillade(func, count);
        }
        "StormRain" if part == 2 => {
            let overlap = func.data_opt("beamOverlapMultiplier").unwrap_or(1.0);
            storm_rain(func, overlap);
        }
        "StormRainAltX" if part == 2 => {
            let arrows = func.data_opt("activeArrowMultiplier").unwrap_or(1.0);
            let allowed = func.base("StormRainAllowedStormArrows");
            storm_rain(func, arrows.min(allowed));
        }
        "StormRainAltY" if part == 2 => {
            let arrows = func.base("StormRainAllowedStormArrows");
            storm_rain(func, arrows);
        }
        "PoisonousConcoction" | "PoisonousConcoctionAltX" => poisonous_concoction(func),
        _ => return false,
    }
    true
}

/// Later projectiles deal less damage.
fn lancing_steel(func: &mut SkillFunc<'_, '_>, count: f64) {
    let reduced = (count - 1.0) / count;
    let more = (func.more("LancingSteelSubsequentDamage") - 1.0) * 100.0 * reduced;
    func.set("dpsMultiplier", count);
    func.add("Damage", ModType::More, more);
}

fn shrapnel_ballista(func: &mut SkillFunc<'_, '_>, count: f64) {
    if !func.flag("SequentialProjectiles") {
        let nova = if func.skill.has_type("Rain") {
            count
        } else {
            1.0
        };
        let overlap = func
            .data_opt("ShrapnelBallistaProjectileOverlap")
            .unwrap_or(nova);
        func.scale_dps(overlap.min(count));
    }
    let splits = func.out.stat("SplitCount");
    if splits > 0.0 {
        let returning = ModTag::condition("ReturningProjectile");
        func.add_tagged("DPS", ModType::More, splits * 100.0, Some(returning));
    }
}

fn tornado_shot(func: &mut SkillFunc<'_, '_>, count: f64) {
    if func.out.stat("ReturnChance") != 0.0 {
        return;
    }
    let primary = if func.has_sequential_projectiles() {
        1.0
    } else {
        count
    };
    let average = primary + func.out.stat("SplitCount");
    let secondary = func.base("tornadoShotSecondaryProjectiles");
    let chance = func
        .data_opt("tornadoShotSecondaryHitChance")
        .unwrap_or(20.0 * secondary);
    func.scale_dps(1.0 + (chance / 100.0).min(1.0) * average);
}

fn kinetic_fusillade(func: &mut SkillFunc<'_, '_>, count: f64) {
    func.set("dpsMultiplier", count);
    let per_projectile = func.data("damagePerProjectile");
    if per_projectile != 0.0 && count > 1.0 {
        let more = per_projectile * (count - 1.0) / 2.0;
        func.add("Damage", ModType::More, more);
        func.out.set("KineticFusilladeAvgMoreMult", more);
    }
}

/// Projectiles of Kinetic Fusillade hover before they fire, which limits the useful attack rate.
pub(super) fn kinetic_fusillade_rate(func: &mut SkillFunc<'_, '_>) {
    let count = if func.part() == 1 {
        func.out.stat("ProjectileCount")
    } else {
        1.0
    };
    let hover = func.data("duration") + func.data("delayPerProjectile") * (count - 1.0);
    let delay = timing::tick_round(
        hover * func.out.stat("DurationMod"),
        func.env.constants.misc.server_tick_rate,
    );
    if delay <= 0.0 {
        return;
    }
    let max_rate = 1.0 / delay;
    func.out.set("KineticFusilladeMaxEffectiveAPS", max_rate);
    let rate = func.out.stat("Speed");
    if func.part() == 1 && rate > max_rate {
        func.scale_dps(max_rate / rate);
    }
}

fn storm_rain(func: &mut SkillFunc<'_, '_>, overlap: f64) {
    let interval = func.data("hitFrequency") / (1.0 + func.inc(&["StormRainBeamFrequency"]));
    func.set("hitTimeOverride", interval);
    func.set("dpsMultiplier", overlap);
}

/// Adds chaos damage from the life flask charges that Poisonous Concoction consumes.
fn poisonous_concoction(func: &mut SkillFunc<'_, '_>) {
    let recovery = func.env.db.state.multipliers.get("LifeFlaskRecovery");
    let added = recovery.copied().unwrap_or(0.0) * func.base("ChaosPerLifeFlaskPercent") / 100.0;
    if added != 0.0 {
        for bound in ["ChaosMin", "ChaosMax"] {
            func.add(bound, ModType::Base, added);
        }
    }
}
