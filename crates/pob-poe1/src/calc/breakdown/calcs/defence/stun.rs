//! Stun threshold, duration, and chance (`CalcDefence.lua:2175-2266`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f, ne};

use super::color;

/// `breakdown.StunThreshold` and `breakdown.StunAvoidChance`: the base, its source, the
/// increase, and the threshold.
pub(in crate::calc) fn threshold(
    b: &mut Breakdowns,
    (base, source): (f64, &str),
    (scale, total): (f64, f64),
) {
    let mut lines = vec![format!("{} ^8(base from {source})", d(base))];
    if ne(scale, 1.0) {
        lines.push(format!("* {} ^8(increased threshold)", f(scale, 2)));
        lines.push(format!("= {}", d(total)));
    }
    b.set("StunThreshold", lines);
    b.set(
        "StunAvoidChance",
        vec![
            format!(
                "{}NOTE: Having any energy shield when the hit occurs grants 50% chance to avoid \
                 stun.",
                color::CUSTOM
            ),
            format!(
                "{}POB only applies this modifier when ES > Total incoming damage.",
                color::CUSTOM
            ),
        ],
    );
}

/// The durations of stun and block recovery.
pub(in crate::calc) struct Durations {
    pub base: f64,
    pub duration: f64,
    pub stun_recovery: f64,
    pub block_recovery: f64,
    pub stun: f64,
    pub block: f64,
}

/// `breakdown.StunDuration` and `breakdown.BlockDuration`. `None` when the character cannot be
/// stunned.
pub(in crate::calc) fn durations(b: &mut Breakdowns, durations: Option<&Durations>) {
    let Some(times) = durations else {
        b.set("StunDuration", vec!["Cannot be Stunned".to_owned()]);
        b.set("BlockDuration", vec!["Cannot be Stunned".to_owned()]);
        return;
    };
    let base = format!("{}s ^8(base)", f(times.base, 2));
    let mut stun = vec![base.clone()];
    let mut block = vec![base];
    if ne(times.duration, 1.0) {
        let line = format!("* {} ^8(increased duration)", f(times.duration, 2));
        stun.push(line.clone());
        block.push(line);
    }
    if ne(times.stun_recovery, 1.0) {
        stun.push(format!(
            "/ {} ^8(increased/reduced recovery)",
            f(times.stun_recovery, 2)
        ));
    }
    if ne(times.block_recovery, 1.0) {
        block.push(format!(
            "/ {} ^8(increased/reduced block recovery)",
            f(times.block_recovery, 2)
        ));
    }
    for (lines, total) in [(&mut stun, times.stun), (&mut block, times.block)] {
        lines.push("rounded up to nearest server tick".to_owned());
        lines.push(format!("= {}s", f(total, 2)));
    }
    b.set("StunDuration", stun);
    b.set("BlockDuration", block);
}

/// The chance to be stunned by the hit of the enemy.
pub(in crate::calc) struct SelfStun {
    pub base_mult: f64,
    pub damage: f64,
    pub threshold: f64,
    pub base_chance: f64,
    pub min_chance: f64,
    pub not_avoid: f64,
    pub chance: f64,
}

/// `breakdown.SelfStunChance` (`CalcDefence.lua:2250-2265`).
pub(in crate::calc) fn self_stun(b: &mut Breakdowns, stun: &SelfStun) {
    let mut lines = vec![
        format!("{}% ^8(stun multiplier)", d(stun.base_mult)),
        format!("* {} ^8(effective enemy stun damage)", f(stun.damage, 1)),
        format!("/ {} ^8(stun threshold)", d(stun.threshold)),
    ];
    if stun.base_chance < stun.min_chance {
        lines.push(format!("= {}%", f(stun.base_chance, 2)));
        lines.push(format!(
            "Stun Chance has to be more than {}% to stun.",
            d(stun.min_chance)
        ));
    } else {
        if ne(stun.not_avoid, 100.0) {
            lines.push(format!(
                "* {} ^8(1 - chance to avoid stun)",
                f(stun.not_avoid / 100.0, 2)
            ));
        }
        lines.push(format!("= {}%", f(stun.chance, 2)));
    }
    b.set("SelfStunChance", lines);
}
