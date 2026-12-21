//! Skills whose damage scales with their duration, stages, or distance.

use super::SkillFunc;
use crate::calc::offense::skill::MainSkill;
use crate::calc::offense::timing;
use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModTag, ModType, MultiplierTag};

/// Time between two hits of one Spark projectile on the same enemy.
const SPARK_HIT_INTERVAL: f64 = 0.66;

/// Applies the rule of the skill.
pub(super) fn apply(func: &mut SkillFunc<'_, '_>) {
    let id = func.id().to_owned();
    let part = func.part();
    match id.as_str() {
        "Earthquake" => {
            let per_100ms = func.inc(&["EarthquakeDurationIncDamage"]) * 100.0;
            let damage = per_100ms * duration_ticks(func);
            func.add("Damage", ModType::Inc, damage);
        }
        "VoltaxicBurst" => {
            let per_100ms = func.inc(&["VoltaxicDurationIncDamage"]) * 100.0;
            let damage = per_100ms * duration_ticks(func);
            func.add("Damage", ModType::Inc, damage);
        }
        "FrostBombAltY" => {
            let ticks = duration_ticks(func);
            func.add("Multiplier:100msFrostBombDuration", ModType::Base, ticks);
        }
        "InfernalBlow" | "InfernalBlowAltX" => infernal_blow(func),
        "Perforate" | "PerforateAltX" | "PerforateAltY" => {
            let dps = func.data_opt("dpsMultiplier").unwrap_or(1.0).max(1.0);
            func.set("dpsMultiplier", dps);
        }
        "BladeBlast" | "BladeBlastAltX" => {
            let blades = func.data_opt("dpsBaseMultiplier").unwrap_or(1.0);
            func.scale_dps(blades);
            if part == 2 {
                func.set("hitTimeOverride", 1.0);
            }
        }
        "BladeFlurry" | "BladeFlurryAltX" if part == 2 => blade_flurry(func),
        "ChargedDash" | "ChargedDashAltX" if part == 3 => {
            let more = func.inc(&["chargedDashFinalDamageModifier"]) * 100.0;
            func.db.add_mod(
                Mod::number("Damage", ModType::More, more)
                    .with_flags(ModFlags::ATTACK)
                    .with_source("Skill:ChargedDash"),
            );
        }
        "TornadoAltY" => {
            if let Some(interval) = func.data_opt("damageInterval") {
                func.set("hitTimeOverride", interval);
            }
            let stages = func.multiplier("TornadoofElementalTurbulenceStage");
            func.scale_dps(stages.max(1.0));
        }
        "EyeOfWinter" | "EyeOfWinterAltX" | "EyeOfWinterAltY" => {
            let more = func.base("EyeOfWinterRamp");
            ramp(
                func,
                "Damage",
                ModType::More,
                more,
                [(0.0, 0.0), (60.0, 1.0)],
            );
        }
        "FreezingPulse" => {
            ramp(
                func,
                "Damage",
                ModType::More,
                -50.0,
                [(0.0, 0.0), (60.0, 1.0)],
            );
            let chance = [(0.0, 1.0), (15.0, 0.0)];
            ramp(func, "EnemyFreezeChance", ModType::Base, 25.0, chance);
        }
        "Spark" | "SparkAltX" | "SparkAltY" if part == 2 => {
            let hits = 1.0 + (func.out.stat("Duration") / SPARK_HIT_INTERVAL).floor();
            func.scale_dps(hits);
            let multiplier = func.data("dpsMultiplier");
            func.out.set("SkillDPSMultiplier", multiplier);
        }
        "StormBurst" | "StormBurstAltX" => storm_burst(func, id == "StormBurst"),
        "WaveOfConviction" | "WaveOfConvictionAltY" => wave_of_conviction(func),
        _ => {}
    }
}

/// Duration of the skill in whole units of 100 ms.
fn duration_ticks(func: &SkillFunc<'_, '_>) -> f64 {
    (func.data("duration") * func.out.stat("DurationMod") * 10.0).floor()
}

/// Adds a modifier that scales with the distance. The projectile speed scales the distances.
fn ramp(
    func: &mut SkillFunc<'_, '_>,
    name: &str,
    mod_type: ModType,
    value: f64,
    points: [(f64, f64); 2],
) {
    if value == 0.0 {
        return;
    }
    let speed = func.out.stat("ProjectileSpeedMod");
    let ramp = points.map(|(at, scale)| (at * speed, scale)).to_vec();
    func.add_tagged(name, mod_type, value, Some(ModTag::DistanceRamp { ramp }));
}

fn infernal_blow(func: &mut SkillFunc<'_, '_>) {
    let effect = func.base("DebuffEffect");
    if matches!(func.part(), 2 | 3) {
        let stacks = ModTag::Multiplier(MultiplierTag {
            var: "DebuffStack".to_owned(),
            base: effect - 100.0,
            ..MultiplierTag::default()
        });
        func.add_tagged("Damage", ModType::More, effect, Some(stacks));
    }
    if func.part() == 3 {
        func.set("dpsMultiplier", 1.0 / 6.0);
    }
}

/// Averages the hits of all stages of the channeled attack.
fn blade_flurry(func: &mut SkillFunc<'_, '_>) {
    let stages = func.data("numStages");
    if stages <= 0.0 {
        return;
    }
    let total: f64 = std::iter::successors(Some(1.0), |stage| Some(stage + 1.0))
        .take_while(|stage| *stage <= stages)
        .map(|stage| 0.8 + 0.2 * stage)
        .sum();
    let multiplier = total / (0.8 + 0.2 * stages) / stages + 1.0;
    func.set("dpsMultiplier", multiplier);
}

fn storm_burst(func: &mut SkillFunc<'_, '_>, has_two_orb_parts: bool) {
    let duration = func.data("duration") * func.out.stat("DurationMod");
    let period = func.data("repeatFrequency");
    if period <= 0.0 {
        return;
    }
    match (func.part(), has_two_orb_parts) {
        (2, true) => func.scale_dps(1.0 + (duration / period).floor()),
        (3, true) | (2, false) => {
            let jumps = ((duration + 0.001) / period).floor();
            let more = func.data("remainingDurationDamage") * jumps - 100.0;
            func.add("Damage", ModType::More, more.max(0.0));
        }
        _ => {}
    }
}

fn wave_of_conviction(func: &mut SkillFunc<'_, '_>) {
    let Some(duration) = func.data_opt("duration") else {
        return;
    };
    let ticks = (timing::tick_round(duration, func.env.constants.misc.server_tick_rate)
        * func.out.stat("DurationMod")
        * 10.0)
        .floor();
    let multiplier = func.inc(&["WaveOfConvictionDurationDotMulti"]) * ticks;
    let expired = ModTag::multiplier("WoCDurationExpired");
    func.add_tagged("DotMultiplier", ModType::Base, multiplier, Some(expired));
}

/// Increases to the speed of arrows also apply to the area of effect.
pub(super) fn arrow_speed_to_area(func: &mut SkillFunc<'_, '_>) {
    let bow = EvalConfig {
        flags: ModFlags::BOW,
        ..EvalConfig::default()
    };
    for entry in func
        .db
        .tabulate(Some(ModType::Inc), &["ProjectileSpeed"], &bow)
    {
        let mut area = entry.source_mod;
        "AreaOfEffect".clone_into(&mut area.name);
        func.db.add_mod(area);
    }
}

/// Additional range of the weapons of Cyclone. Two weapons give their average.
pub(super) fn melee_range(func: &mut SkillFunc<'_, '_>) {
    let db = &*func.db;
    let bonus = |skill: &MainSkill<'_>, cfg: &EvalConfig| {
        let sum = |names: [&str; 2]| {
            let [flat, meters] = names.map(|name| db.sum(ModType::Base, &[name], cfg));
            flat + 10.0 * meters
        };
        match skill.weapon.as_ref() {
            Some(weapon) if weapon.range.is_some() => {
                weapon.range_bonus + sum(["MeleeWeaponRange", "MeleeWeaponRangeMetre"])
            }
            _ => sum(["UnarmedRange", "UnarmedRangeMetre"]),
        }
    };
    let main = bonus(func.skill, func.cfg);
    let range = func
        .skill
        .off_hand_pass(func.env)
        .map_or(main, |off| f64::midpoint(main, bonus(&off, &off.config())));
    func.add("Multiplier:AdditionalMeleeRange", ModType::Base, range);
}

/// Rage that Rage Vortex sacrifices.
pub(super) fn rage_vortex(func: &mut SkillFunc<'_, '_>) {
    if func.part() != 2 {
        return;
    }
    let share = func.data("MaxRageVortexSacrificePercentage") / 100.0;
    let most = (share * func.base("MaximumRage")).floor();
    let configured = func.multiplier("RageSacrificedStacks");
    let stacks = if configured > 0.0 {
        configured.min(most)
    } else {
        most
    };
    func.add("Multiplier:RageSacrificed", ModType::Base, stacks);
}
