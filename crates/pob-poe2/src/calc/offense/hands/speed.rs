//! Attack and cast rates of one weapon or spell pass.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::burst::repeats;
use super::super::extra::{has_no_use_time, warcry_cast_time};
use super::super::mechanics::{
    ReloadStats, SpeedInput, base_time, crossbow_reload, is_self_cast, skill_cooldown, speed,
};
use super::super::triggers::trigger_rate;
use super::PassContext;
use crate::calc::items::Weapon;

pub(super) struct HandSpeed {
    pub(super) speed: f64,
    pub(super) base_time: Option<f64>,
    /// Speed without the limits of the cooldown, the server tick, and the reload
    /// (`output.CastRate`).
    pub(super) cast_rate: f64,
    pub(super) skill_cooldown: Option<f64>,
    pub(super) pass_cooldown: Option<f64>,
    pub(super) reload: Option<ReloadStats>,
    /// `(use_rate, charge_rate)` when Plague Bearer caps the release rate.
    pub(super) plague_speed: Option<(f64, f64)>,
}

/// Base time that the skill uses instead of its cast time or the attack time of the weapon. An
/// attack that uses its cast time scales with the local attack speed of the weapon
/// (`CalcOffence.lua:3038-3050`).
fn cast_time_override(
    ctx: &PassContext<'_>,
    weapon: Option<&Weapon>,
    is_attack: bool,
) -> Option<f64> {
    let data = &ctx.setup.data;
    if !is_attack {
        return data.get("castTimeOverride").copied();
    }
    data.get("castTimeOverridesAttackTime")?;
    let local_speed = weapon.map_or(0.0, |w| w.local_speed_inc);
    data.get("castTimeOverride").copied().or_else(|| {
        ctx.main
            .skill
            .cast_time
            .map(|time| time / (1.0 + local_speed / 100.0))
    })
}

fn fixed_speed(ctx: &PassContext<'_>, cooldown: Option<f64>, is_attack: bool) -> Option<HandSpeed> {
    let data = |key: &str| ctx.setup.data.get(key).copied().filter(|&v| v > 0.0);
    let fixed_cast_time = data("fixedCastTime").and(ctx.main.skill.cast_time);
    let speed = if has_no_use_time(ctx.main.skill, ctx.setup) {
        0.0
    } else {
        data("timeOverride")
            .or(fixed_cast_time)
            .map(|time| 1.0 / time)
            .or_else(|| trigger_rate(ctx.setup))?
    };
    Some(HandSpeed {
        speed,
        base_time: None,
        cast_rate: speed,
        skill_cooldown: cooldown,
        pass_cooldown: (!is_attack).then_some(cooldown).flatten(),
        reload: None,
        plague_speed: None,
    })
}

fn apply_speed_limits(
    ctx: &PassContext<'_>,
    cfg: &EvalConfig,
    weapon: Option<&Weapon>,
    (mut spd, repeats, cooldown): (f64, f64, Option<f64>),
) -> (f64, Option<ReloadStats>, Option<(f64, f64)>) {
    if let Some(cd) = cooldown
        && !ctx.db.flag(&["CooldownDoesNotLimitSkillSpeed"], cfg)
    {
        spd = spd.min(repeats / cd);
    }
    if !ctx.setup.types.contains("Channel") {
        spd = spd.min(ctx.tick_rate * repeats);
    }
    let reload = crossbow_reload(ctx.db, cfg, weapon, ctx.setup, spd);
    if let Some(r) = &reload
        && r.chance_no_consume < 100.0
    {
        let total = r.total_firing_time + r.effective_reload_time;
        if total > 0.0 {
            spd = r.effective_bolt_count / total;
        }
    }
    let plague_speed = ctx
        .setup
        .data
        .get("plagueBearerChargeRate")
        .copied()
        .map(|charge_rate| {
            let use_rate = spd;
            spd = spd.min(charge_rate);
            (use_rate, charge_rate)
        });
    (spd, reload, plague_speed)
}

pub(super) fn eval_hand_speed(
    ctx: &PassContext<'_>,
    cfg: &EvalConfig,
    weapon: Option<&Weapon>,
    is_attack: bool,
) -> HandSpeed {
    let cooldown = skill_cooldown(ctx.db, cfg, ctx.setup, ctx.level_def, ctx.tick_rate)
        .map(|cooldown| cooldown.value);
    if let Some(fixed) = fixed_speed(ctx, cooldown, is_attack) {
        return fixed;
    }
    let repeats = repeats(ctx.db, cfg, &ctx.setup.types);
    let speed_input = SpeedInput {
        skill: ctx.main.skill,
        weapon,
        attack_multiplier: ctx
            .level_def
            .and_then(|l| l.attack_speed_multiplier)
            .unwrap_or(0.0)
            + ctx
                .setup
                .data
                .get("attackSpeedFinal")
                .copied()
                .unwrap_or(0.0),
        additional_attack_time: ctx
            .level_def
            .and_then(|l| l.additional_attack_time)
            .unwrap_or(0.0),
        cast_time_override: cast_time_override(ctx, weapon, is_attack),
        action_speed: ctx.action_speed,
        tick_rate: ctx.tick_rate,
        channeled: ctx.setup.types.contains("Channel"),
        self_cast: is_self_cast(ctx.setup),
        repeats,
    };
    let mut spd = speed(&speed_input, ctx.db, cfg);
    let triggered = ctx.setup.data.get("triggered").is_some_and(|v| *v != 0.0);
    if triggered && !is_attack && ctx.main.skill.cast_time == Some(0.0) {
        // Only the cooldown limits a triggered skill without a source (`CalcOffence.lua:2999`).
        spd = f64::INFINITY;
    }
    if cfg.base_flags.contains("warcry") {
        spd = 1.0 / warcry_cast_time(ctx.db, cfg, ctx.setup, ctx.action_speed, ctx.tick_rate);
        if is_self_cast(ctx.setup) {
            spd *= ctx.action_speed;
        }
    }
    if cfg.base_flags.contains("totem") {
        let any = EvalConfig::default();
        spd *= 1.0 + ctx.env.db.sum(ModType::Inc, &["TotemActionSpeed"], &any) / 100.0;
    }
    let cast_rate = spd;
    let (spd, reload, plague_speed) =
        apply_speed_limits(ctx, cfg, weapon, (spd, repeats, cooldown));
    HandSpeed {
        speed: spd,
        base_time: base_time(&speed_input, ctx.db, cfg),
        cast_rate,
        skill_cooldown: cooldown,
        pass_cooldown: cooldown,
        reload,
        plague_speed,
    }
}
