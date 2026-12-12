//! Damage in player versus player combat, when the build has the `PvpScaling` input
//! (`CalcOffence.lua:4857-4950`). No config option sets it, but upstream reads it from the file.

use pob_core::breakdown::lua_format::f;
use pob_core::mod_db::ModStore;

use super::super::hands::{CombinedHandStats, HandResult, PassContext};
use super::hands::output_prefixes;
use crate::calc::damage::TYPES;
use crate::calc::output::CalcOutput;

/// Highest time of a use that the scaling accepts, in seconds.
const MAX_TIME: f64 = 2_147_483_647.0;

/// Whether the build scales its damage for player versus player combat.
pub(in crate::calc) fn enabled(ctx: &PassContext<'_>) -> bool {
    ctx.env.config.flag("PvpScaling") == Some(true)
}

/// Sets `PvpAverageHit`, `PvpAverageDamage`, and `PvpTotalDPS` of each pass, and combines the
/// weapons of an attack (`combineStat` with `"DPS"`).
pub(in crate::calc::offence) fn record(
    ctx: &PassContext<'_>,
    (passes, comb): (&[HandResult], &CombinedHandStats),
    (is_attack, shield_attack, combines_hits): (bool, bool, bool),
    out: &mut CalcOutput,
) {
    if !enabled(ctx) {
        return;
    }
    let speed = comb.hit_speed.unwrap_or(comb.speed);
    let prefixes = output_prefixes(is_attack, shield_attack);
    let mut totals = Vec::new();
    for (prefix, pass) in prefixes.into_iter().zip(passes) {
        let time = use_time(ctx, pass, speed);
        totals.push(record_pass(
            ctx,
            pass,
            (prefix, is_attack),
            (time, speed),
            out,
        ));
    }
    if !is_attack {
        return;
    }
    for (index, stat) in ["PvpAverageDamage", "PvpTotalDPS"].into_iter().enumerate() {
        let value = match totals.as_slice() {
            [main, off] if combines_hits => main[index] + off[index],
            [main, off] => f64::midpoint(main[index], off[index]),
            [single, ..] => single[index],
            [] => continue,
        };
        out.set(stat, value);
    }
}

/// The time of a use: the override of the config, the cooldown of the skill, or the time
/// between hits. Upstream also reads the time of a mine or a trap, which `PoE` 2 does not have.
fn use_time(ctx: &PassContext<'_>, pass: &HandResult, speed: f64) -> f64 {
    if let Some(ms) = ctx.env.config.number("multiplierPvpTvalueOverride") {
        return ms / 1000.0;
    }
    let cooldown = (ctx.setup.data.get("cooldown").copied())
        .or_else(|| ctx.level_def.and_then(|level| level.cooldown));
    let time = cooldown.unwrap_or_else(|| {
        1.0 / (speed / ctx.action_speed) * ctx.db.more(&["PvpTvalueMultiplier"], &pass.cfg)
    });
    if time > MAX_TIME { 1.0 } else { time }
}

/// Sets the outputs and the breakdowns of one pass, and returns its average damage and DPS.
fn record_pass(
    ctx: &PassContext<'_>,
    pass: &HandResult,
    (prefix, is_attack): (&str, bool),
    (time, speed): (f64, f64),
    out: &mut CalcOutput,
) -> [f64; 2] {
    let (mut min, mut max) = (0.0, 0.0);
    for index in 0..TYPES.len() {
        let hit = pass.hits.mitigated_hit(index);
        (min, max) = (min + hit.min, max + hit.max);
    }
    let average = |kind: &str| {
        let index = TYPES.iter().position(|t| *t == kind);
        index.map_or(0.0, |index| pass.hits.mitigated_hit(index).average)
    };
    let non_elemental = (average("Physical") + average("Chaos")) / (min + max) * 2.0;
    let multiplier = ctx.db.more(&["PvpDamageMultiplier"], &pass.cfg);
    let scaling = ctx.env.misc.pvp.scaling();
    let scaled = scaling.hit(pass.average_hit, time, non_elemental, multiplier);
    // Upstream replaces a value that is not a number with 0.
    let finite = |value: f64| if value.is_nan() { 0.0 } else { value };
    let hit = finite(scaled.total);
    let damage = finite(scaled.total * pass.hit_chance / 100.0);
    let dps = finite(scaled.total * pass.hit_chance / 100.0 * speed * pass.dps_multiplier);
    out.set(&format!("{prefix}PvpAverageHit"), hit);
    out.set(&format!("{prefix}PvpAverageDamage"), damage);
    out.set(&format!("{prefix}PvpTotalDPS"), dps);
    if let Some(b) = out.breakdown() {
        b.set(
            format!("{prefix}PvpAverageHit"),
            scaling.breakdown(&scaled, hit),
        );
        if is_attack {
            let label = if prefix == "MainHand." {
                "Main Hand"
            } else {
                "Off Hand"
            };
            let lines = vec![
                format!("{label}:"),
                format!("{} ^8(average pvp hit)", f(hit, 1)),
                format!("x {} ^8(chance to hit)", f(pass.hit_chance / 100.0, 2)),
                format!("= {}", f(damage, 1)),
            ];
            b.set(format!("{prefix}PvpAverageDamage"), lines);
        }
    }
    [damage, dps]
}
