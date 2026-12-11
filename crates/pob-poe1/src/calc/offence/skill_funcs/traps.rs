//! Traps that stay active and hit several times.

use super::SkillFunc;
use super::area_overlap::circle_overlap;
use crate::calc::modlib::modifier;
use crate::calc::offence::timing;
use pob_core::mod_db::{ModStore, ModType};

const TRAP_SPEED: &str = "TrapThrowingSpeed";

/// Applies the rule of a trap. Returns false for a skill without such a rule.
pub(super) fn apply(func: &mut SkillFunc<'_, '_>) -> bool {
    let id = func.id().to_owned();
    match id.as_str() {
        "FlamethrowerTrap" | "FlamethrowerTrapAltX" => flamethrower(func, id == "FlamethrowerTrap"),
        "ExplosiveTrap" | "ExplosiveTrapAltX" => explosive(func),
        "SeismicTrap" => {
            let rate = wave_rate(func, &[TRAP_SPEED, "SeismicPulseFrequency"]);
            func.out.set("WavePulseRate", rate);
            let pulses = pulse(func, rate);
            let active = pulses / trap_cooldown(func);
            waves(func, Some(active));
        }
        "SeismicTrapAltX" => waves(func, None),
        "LightningSpireTrap" | "LightningSpireTrapAltX" | "LightningSpireTrapAltY" => {
            lightning_spire(func, &id);
        }
        _ => return false,
    }
    true
}

/// Cooldown of the trap (`TrapCooldown`).
fn trap_cooldown(func: &SkillFunc<'_, '_>) -> f64 {
    let base = func
        .data_opt("trapCooldown")
        .or_else(|| func.skill.level?.cooldown)
        .unwrap_or(0.0);
    let fixed = func
        .db
        .override_val(&["CooldownRecovery"], func.cfg)
        .and_then(|value| value.as_number());
    let recovery = modifier(func.db, func.cfg, &["CooldownRecovery"]);
    timing::tick_round(fixed.unwrap_or(base / recovery))
}

fn flamethrower(func: &mut SkillFunc<'_, '_>, has_parts: bool) {
    let active = func.out.stat("Duration") / trap_cooldown(func);
    func.out.set("AverageActiveTraps", active);
    let (slow, all) = (
        has_parts && matches!(func.part(), 2 | 4),
        !has_parts || matches!(func.part(), 3 | 4),
    );
    func.set("hitTimeOverride", if slow { 0.3 } else { 0.1 });
    if all {
        func.scale_dps(active);
    }
}

fn explosive(func: &mut SkillFunc<'_, '_>) {
    let spread = func.out.stat("AreaOfEffectRadiusSecondary");
    let enemy = func.enemy_radius();
    let radii = timing::tertiary_radii(func.db, func.cfg, func.out);
    let count = f64::from(u32::try_from(radii.len()).unwrap_or(1).max(1));
    let overlap = radii
        .iter()
        .map(|radius| circle_overlap(enemy, *radius, spread))
        .sum::<f64>()
        / count;
    let explosions = func.base("SmallExplosions");
    func.out.set("OverlapChance", overlap * 100.0);
    func.out.set("SmallExplosionsPerTrap", explosions);
    match func.part() {
        2 => func.scale_shown_dps(1.0 + explosions * overlap),
        3 => func.scale_shown_dps(1.0 + explosions),
        _ => {}
    }
}

/// Waves for each second. The modifiers `faster` apply to the wave rate.
fn wave_rate(func: &SkillFunc<'_, '_>, faster: &[&str]) -> f64 {
    let speed = if faster.is_empty() {
        1.0
    } else {
        modifier(func.db, func.cfg, faster)
    };
    speed / func.data("repeatInterval")
}

/// Sets the hit time and the pulses of one trap. Returns the time that the pulses take.
fn pulse(func: &mut SkillFunc<'_, '_>, rate: f64) -> f64 {
    func.set("hitTimeOverride", 1.0 / rate);
    let duration = func.data("duration") * modifier(func.db, func.cfg, &["Duration"]);
    let pulses = (duration * rate).floor();
    func.out.set("PulsesPerTrap", pulses);
    pulses / rate
}

/// Scales the damage by the number of waves and active traps of the selected part.
fn waves(func: &mut SkillFunc<'_, '_>, active_traps: Option<f64>) {
    let overlap = circle_overlap(
        func.enemy_radius(),
        func.out.stat("AreaOfEffectRadiusSecondary"),
        func.out.stat("AreaOfEffectRadius"),
    );
    func.out.set("OverlapChance", overlap * 100.0);
    let max_waves = func.base("MaximumWaves");
    let traps = active_traps.unwrap_or(1.0);
    if let Some(active) = active_traps {
        func.out.set("AverageActiveTraps", active);
    }
    let multiplier = match func.part() {
        2 => max_waves * overlap,
        3 => max_waves,
        4 => traps,
        5 => traps * max_waves * overlap,
        6 => traps * max_waves,
        _ => return,
    };
    func.scale_shown_dps(multiplier);
}

fn lightning_spire(func: &mut SkillFunc<'_, '_>, id: &str) {
    let radius = func.data("radius");
    func.out.set("AreaOfEffectRadius", radius);
    let faster: &[&str] = if id == "LightningSpireTrap" {
        &[TRAP_SPEED]
    } else {
        &[]
    };
    let rate = wave_rate(func, faster);
    if id == "LightningSpireTrap" {
        func.out.set("WavePulseRate", rate);
    }
    let active_time = pulse(func, rate);
    let time_per_trap = if id == "LightningSpireTrapAltX" {
        throw_time(func)
    } else {
        trap_cooldown(func)
    };
    waves(func, Some(active_time / time_per_trap));
}

/// Time to throw one Lightning Spire Trap of Overloading, which has no cooldown.
fn throw_time(func: &SkillFunc<'_, '_>) -> f64 {
    let speed = modifier(func.db, func.cfg, &[TRAP_SPEED]) * (1.0 + func.inc(&["ActionSpeed"]))
        / func.db.sum(ModType::Base, &["TrapThrowingTime"], func.cfg);
    1.0 / speed.min(super::super::SERVER_TICK_RATE)
}
