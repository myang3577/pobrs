//! Per-hand and offhand shield pass evaluation and dual-wield combination.

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};
use pob_data_gen::game_data::SkillLevelDef;

use super::accuracy::{
    AttackAccuracy, HitChanceResult, accuracy_rating, attack_hit_chance, enemy_block_chance,
};
use super::burst::{dps_multiplier, repeats};
use super::extra::has_no_use_time;
use super::extra::{
    ExertedAttacks, HitTiming, HitTimingInput, exerted_attacks, hit_rate, hit_timing,
    shield_weapon, warcry_cast_time,
};
use super::hit::crit::{CritChanceParts, crit_store, eval_crit, pass_base_crit};
use super::hit::hit_damage::evaluate_hit_damage;
use super::mechanics::{
    ReloadStats, SpeedInput, base_time, crossbow_reload, is_self_cast, skill_cooldown, speed,
};
use super::skill_cfg::{is_fake_hit, is_weapon_attack, skill_cfg};
use super::triggers::trigger_rate;
use crate::calc::breakdown::calcs;
use crate::calc::breakdown::calcs::offence::PassBreakdowns;
use crate::calc::damage::{Damage, Enemy, HitPass, TYPES};
use crate::calc::items::Weapon;
use crate::calc::setup::Env;
use crate::calc::skill::{self, MainSkill, SkillSetup};

/// Evaluated offence stats for one weapon/spell hand pass.
#[derive(Debug, Clone)]
pub(in crate::calc) struct HandResult {
    pub cfg: EvalConfig,
    pub hits: HitPass,
    pub acc_hit_chance: f64,
    pub hit_chance: f64,
    pub uncapped_acc_hit: Option<f64>,
    pub accuracy: Option<AttackAccuracy>,
    pub enemy_block: f64,
    pub speed: f64,
    pub cast_rate: f64,
    pub hit_time: f64,
    /// Rate of hits of a skill with a fixed hit time (`output.HitSpeed`).
    pub hit_speed: Option<f64>,
    pub hit_time_override: Option<f64>,
    /// What the hit timing depends on, to time the combined hands again.
    pub timing_input: HitTimingInput,
    /// Global skill cooldown (`output.Cooldown`) reported and used by costs.
    pub skill_cooldown: Option<f64>,
    /// Per-pass cooldown (`pass.output.Cooldown`), `None` for attacks under `timeOverride`.
    pub cooldown: Option<f64>,
    pub crit_chance: f64,
    pub crit_multiplier: f64,
    pub pre_effective_crit: f64,
    pub pre_effective_crit_multiplier: Option<f64>,
    pub pre_bifurcate_crit: f64,
    pub crit_bifurcates: Option<f64>,
    pub average_hit: f64,
    pub average_damage: f64,
    pub dps_multiplier: f64,
    pub total_dps: f64,
    pub reload: Option<ReloadStats>,
    pub base_dmg: Damage,
    pub summed_dmg: Damage,
    pub exerted: ExertedAttacks,
    /// Time of one use before the modifiers of speed, when the speed comes from it.
    pub base_time: Option<f64>,
    /// The values of the critical hit chance, when modifiers make it.
    pub crit_parts: Option<CritChanceParts>,
    /// The breakdowns of the pass, in a calculation of the Calcs tab.
    pub breakdowns: Option<PassBreakdowns>,
}

pub(in crate::calc) struct PassContext<'a> {
    pub env: &'a Env<'a>,
    pub db: &'a ModDB<'a>,
    pub main: &'a MainSkill<'a>,
    pub setup: &'a SkillSetup,
    pub level_def: Option<&'a SkillLevelDef>,
    /// Level of the skill whose cost the skill has: its own, or the one of its ammunition.
    pub cost_def: Option<&'a SkillLevelDef>,
    pub group_slot: Option<&'a str>,
    pub enemy: &'a Enemy<'a>,
    pub action_speed: f64,
    pub tick_rate: f64,
    pub is_trap_or_mine: bool,
    /// Whether the calculation makes the breakdowns of the Calcs tab.
    pub breakdowns: bool,
}

impl PassContext<'_> {
    /// Base crit chance of the skill: the stat set level row, else the skill level row.
    pub(super) fn skill_crit_chance(&self) -> Option<f64> {
        let level_def = self.level_def?;
        skill::base_crit_chance(self.main.skill, self.setup.stat_set_index, level_def.level)
    }

    /// Base damage multiplier of the skill: the stat set level row, else the skill level row.
    pub(in crate::calc) fn skill_base_multiplier(&self) -> Option<f64> {
        let level_def = self.level_def?;
        skill::base_multiplier(self.main.skill, self.setup.stat_set_index, level_def.level)
    }
}

pub(super) struct CombinedHandStats {
    pub hit_chance: f64,
    pub acc_hit_chance: f64,
    pub speed: f64,
    pub hit_speed: Option<f64>,
    pub hit_time: Option<f64>,
    pub cast_rate: f64,
    pub crit_chance: f64,
    pub crit_multiplier: f64,
    pub average_hit: f64,
    pub average_damage: f64,
    pub total_dps: f64,
    pub dps_multiplier: f64,
}

struct HandSpeed {
    speed: f64,
    base_time: Option<f64>,
    /// Speed without the limits of the cooldown, the server tick, and the reload
    /// (`output.CastRate`).
    cast_rate: f64,
    skill_cooldown: Option<f64>,
    pass_cooldown: Option<f64>,
    reload: Option<ReloadStats>,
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
    Some(ctx.main.skill.cast_time? / (1.0 + local_speed / 100.0))
}

fn eval_hand_speed(
    ctx: &PassContext<'_>,
    cfg: &EvalConfig,
    weapon: Option<&Weapon>,
    is_attack: bool,
) -> HandSpeed {
    let cooldown = skill_cooldown(ctx.db, cfg, ctx.setup, ctx.level_def, ctx.tick_rate)
        .map(|cooldown| cooldown.value);
    if has_no_use_time(ctx.main.skill, ctx.setup) {
        return HandSpeed {
            speed: 0.0,
            base_time: None,
            cast_rate: 0.0,
            skill_cooldown: cooldown,
            pass_cooldown: (!is_attack).then_some(cooldown).flatten(),
            reload: None,
        };
    }
    let data = |key: &str| {
        ctx.setup
            .data
            .get(key)
            .copied()
            .filter(|value| *value > 0.0)
    };
    let fixed_cast_time = data("fixedCastTime").and(ctx.main.skill.cast_time);
    if let Some(speed) = data("timeOverride")
        .or(fixed_cast_time)
        .map(|time| 1.0 / time)
        .or_else(|| trigger_rate(ctx.setup))
    {
        // Upstream computes `globalOutput.Cooldown` before the pass loop, while a fixed time
        // skips the normal speed branch. Attacks use a separate pass output, so their pass
        // cooldown stays `None`, whereas spells share `globalOutput`.
        return HandSpeed {
            speed,
            base_time: None,
            cast_rate: speed,
            skill_cooldown: cooldown,
            pass_cooldown: (!is_attack).then_some(cooldown).flatten(),
            reload: None,
        };
    }
    let repeats = repeats(ctx.db, cfg, &ctx.setup.types);
    let speed_input = SpeedInput {
        skill: ctx.main.skill,
        weapon,
        attack_multiplier: ctx.level_def.and_then(|l| l.attack_speed_multiplier),
        cast_time_override: cast_time_override(ctx, weapon, is_attack),
        action_speed: ctx.action_speed,
        tick_rate: ctx.tick_rate,
        channelled: ctx.setup.types.contains("Channel"),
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
        // Upstream applies the action speed in `calcWarcryCastTime` and again to self-cast
        // skills (`CalcOffence.lua:2977-2986`).
        spd = 1.0 / warcry_cast_time(ctx.db, cfg, ctx.setup, ctx.action_speed, ctx.tick_rate);
        if is_self_cast(ctx.setup) {
            spd *= ctx.action_speed;
        }
    }
    if cfg.base_flags.contains("totem") {
        let totem_speed = ["TotemActionSpeed"];
        let any = EvalConfig::default();
        spd *= 1.0 + ctx.env.db.sum(ModType::Inc, &totem_speed, &any) / 100.0;
    }
    let cast_rate = spd;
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
    HandSpeed {
        speed: spd,
        base_time: base_time(&speed_input, ctx.db, cfg),
        cast_rate,
        skill_cooldown: cooldown,
        pass_cooldown: cooldown,
        reload,
    }
}

/// Chance of a hand pass to hit the enemy.
fn hit_chance_result(ctx: &PassContext<'_>, cfg: &EvalConfig) -> HitChanceResult {
    let is_attack = is_weapon_attack(cfg);
    let always_hits = ctx
        .setup
        .data
        .get("cannotBeEvaded")
        .is_some_and(|v| *v != 0.0);
    if is_attack && is_fake_hit(cfg) {
        // A fake hit cannot miss because it is not a hit (`CalcOffence.lua:2914-2916`).
        HitChanceResult {
            acc_hit: 100.0,
            hit_chance: 100.0,
            uncapped_acc_hit: None,
            ..attack_hit_chance(ctx.env, ctx.db, cfg, always_hits)
        }
    } else if is_attack {
        attack_hit_chance(ctx.env, ctx.db, cfg, always_hits)
    } else {
        let enemy_block = enemy_block_chance(ctx.env, ctx.db, cfg, false);
        HitChanceResult {
            acc_hit: 100.0,
            hit_chance: 100.0 * (1.0 - enemy_block / 100.0),
            uncapped_acc_hit: None,
            accuracy: None,
            enemy_block,
        }
    }
}

/// What the hit timing of a pass depends on.
fn pass_timing_input(
    ctx: &PassContext<'_>,
    cfg: &EvalConfig,
    (time, cooldown): (f64, Option<f64>),
    is_attack: bool,
) -> HitTimingInput {
    HitTimingInput {
        time,
        cooldown,
        is_attack,
        channel_release: ctx.setup.skill_flags.contains("channelRelease")
            || is_attack && ctx.db.flag(&["TriggeredBySnipe"], cfg),
        tick_rate: ctx.tick_rate,
    }
}

pub(super) fn eval_hand_pass(
    ctx: &PassContext<'_>,
    weapon: Option<&Weapon>,
    hand_cond: Option<&str>,
    exert_speed: Option<f64>,
) -> HandResult {
    let mut cfg = skill_cfg(
        ctx.env,
        ctx.main.skill,
        ctx.setup,
        weapon,
        hand_cond,
        ctx.group_slot.map(str::to_owned),
    );
    let is_attack = is_weapon_attack(&cfg);
    if is_attack {
        cfg.stats
            .insert("Accuracy".to_owned(), accuracy_rating(ctx.db, &cfg));
    }
    let hand_speed = eval_hand_speed(ctx, &cfg, weapon, is_attack);
    let spd = hand_speed.speed;
    let cooldown = hand_speed.pass_cooldown;
    let reload = hand_speed.reload;
    let time = if spd > 0.0 { 1.0 / spd } else { 0.0 };

    let hit_res = hit_chance_result(ctx, &cfg);
    let hand_db = crit_store(ctx.db, hit_res.uncapped_acc_hit);
    let base_crit = pass_base_crit(ctx, weapon, is_attack);
    let crit = eval_crit(ctx.env, &hand_db, &cfg, base_crit, hit_res.acc_hit);
    let (crit_chance, crit_multiplier) = (crit.chance, crit.multiplier);
    let acc_hit_chance = hit_res.acc_hit;
    let hit_chance = hit_res.hit_chance;

    let exerted = exerted_attacks(ctx, &cfg, exert_speed.unwrap_or(spd));
    let (skill_base, summed, hits) = evaluate_hit_damage(
        ctx,
        &cfg,
        weapon,
        (&exerted, reload.as_ref()),
        (crit_chance, crit_multiplier),
    );
    for (idx, kind) in TYPES.iter().enumerate() {
        if hits.mitigated_hit(idx).average > 0.0 {
            cfg.conditions.insert(format!("{kind}HasDamage"), true);
        }
    }
    let average_hit = if is_fake_hit(&cfg) {
        0.0
    } else {
        hits.crit_mitigated * crit_chance / 100.0
            + hits.normal_mitigated * (1.0 - crit_chance / 100.0)
    };
    let average_damage = average_hit * hit_chance / 100.0;
    let dps_multiplier = dps_multiplier(ctx, &cfg);
    let timing_input = pass_timing_input(ctx, &cfg, (time, cooldown), is_attack);
    let timing = hit_timing(ctx.setup, &timing_input);
    let total_dps = average_damage * timing.map_or(spd, |t| t.speed) * dps_multiplier;

    let mut result = HandResult {
        cfg,
        hits,
        acc_hit_chance,
        hit_chance,
        uncapped_acc_hit: hit_res.uncapped_acc_hit,
        accuracy: hit_res.accuracy,
        enemy_block: hit_res.enemy_block,
        speed: spd,
        cast_rate: hand_speed.cast_rate,
        hit_time: time,
        hit_speed: timing.map(|t| t.speed),
        hit_time_override: timing.map(|t| t.time),
        timing_input,
        skill_cooldown: hand_speed.skill_cooldown,
        cooldown,
        crit_chance,
        crit_multiplier,
        pre_effective_crit: crit.pre_effective,
        pre_effective_crit_multiplier: crit.pre_effective_multiplier,
        pre_bifurcate_crit: crit.pre_bifurcate,
        crit_bifurcates: crit.bifurcates,
        average_hit,
        average_damage,
        dps_multiplier,
        total_dps,
        reload,
        base_dmg: skill_base,
        summed_dmg: summed,
        exerted,
        base_time: hand_speed.base_time,
        crit_parts: crit.parts,
        breakdowns: None,
    };
    if ctx.breakdowns {
        result.breakdowns = Some(calcs::offence::pass(ctx, weapon, &result));
    }
    result
}

/// Harmonic mean of the speeds of two hands (`combineStat("Speed", "HARMONICMEAN")`).
fn combined_speed(a: f64, b: f64) -> f64 {
    if a == 0.0 || b == 0.0 {
        0.0
    } else {
        2.0 / (1.0 / a + 1.0 / b)
    }
}

/// Hit timing of both hands, from the time of the combined speed (`CalcOffence.lua:3179-3186`
/// and `:3252-3264`).
fn combined_hit_timing(setup: &SkillSetup, input: HitTimingInput, speed: f64) -> Option<HitTiming> {
    let time = if speed == 0.0 { 0.0 } else { 1.0 / speed };
    hit_timing(setup, &HitTimingInput { time, ..input })
}

pub(super) fn combine_hand_passes(
    passes: &[HandResult],
    combines_hits: bool,
    setup: &SkillSetup,
) -> CombinedHandStats {
    if passes.len() == 2 {
        let (a, b) = (&passes[0], &passes[1]);
        let spd = combined_speed(a.speed, b.speed);
        let timing = combined_hit_timing(setup, a.timing_input, spd);
        // Each hand uses the combined hit rate (`CalcOffence.lua:4576`).
        let hand_dps = |h: &HandResult| {
            timing.map_or(h.total_dps, |t| {
                h.average_damage * t.speed * h.dps_multiplier
            })
        };
        let crit = if combines_hits {
            a.crit_chance + b.crit_chance - a.crit_chance * b.crit_chance / 100.0
        } else {
            f64::midpoint(a.crit_chance, b.crit_chance)
        };
        let dps_div = if combines_hits { 1.0 } else { 2.0 };
        return CombinedHandStats {
            hit_chance: f64::midpoint(a.hit_chance, b.hit_chance),
            acc_hit_chance: f64::midpoint(a.acc_hit_chance, b.acc_hit_chance),
            speed: spd,
            hit_speed: timing.map(|t| t.speed),
            hit_time: timing.map(|t| t.time),
            cast_rate: combined_speed(a.cast_rate, b.cast_rate),
            crit_chance: crit,
            crit_multiplier: f64::midpoint(a.crit_multiplier, b.crit_multiplier),
            average_hit: (a.average_hit + b.average_hit) / dps_div,
            average_damage: (a.average_damage + b.average_damage) / dps_div,
            total_dps: (hand_dps(a) + hand_dps(b)) / dps_div,
            dps_multiplier: (a.dps_multiplier + b.dps_multiplier) / dps_div,
        };
    }
    let a = &passes[0];
    CombinedHandStats {
        hit_chance: a.hit_chance,
        acc_hit_chance: a.acc_hit_chance,
        speed: a.speed,
        hit_speed: a.hit_speed,
        hit_time: a.hit_time_override,
        cast_rate: a.cast_rate,
        crit_chance: a.crit_chance,
        crit_multiplier: a.crit_multiplier,
        average_hit: a.average_hit,
        average_damage: a.average_damage,
        total_dps: a.total_dps,
        dps_multiplier: a.dps_multiplier,
    }
}

pub(super) fn build_hand_passes(
    ctx: &PassContext<'_>,
    main_weapon: &Weapon,
    is_attack: bool,
    dual_wield: bool,
    shield_attack: bool,
) -> Vec<HandResult> {
    if shield_attack && ctx.env.gear.has_shield {
        let shield_w = shield_weapon(ctx.setup, ctx.level_def, ctx.skill_crit_chance());
        return vec![eval_hand_pass(
            ctx,
            Some(&shield_w),
            Some("OffHandAttack"),
            None,
        )];
    }
    let mut passes = vec![eval_hand_pass(
        ctx,
        Some(main_weapon),
        is_attack.then_some("MainHandAttack"),
        None,
    )];
    if dual_wield && let Some(offhand) = &ctx.env.gear.offhand {
        // Upstream replaces only the off-hand `AttackRate` with the level `attackTime`.
        let mut offhand = offhand.clone();
        if let Some(ms) = ctx
            .level_def
            .and_then(|l| l.attack_time)
            .filter(|ms| *ms > 0.0)
        {
            offhand.attack_rate = 1000.0 / ms;
        }
        passes.push(eval_hand_pass(
            ctx,
            Some(&offhand),
            Some("OffHandAttack"),
            None,
        ));
        // The Infernal Cry uptime uses the combined speed of both hands (`CalcOffence.lua:3179`).
        let speed = combined_speed(passes[0].speed, passes[1].speed);
        if passes[0].exerted.depends_on_speed() {
            passes[0] = eval_hand_pass(
                ctx,
                Some(main_weapon),
                is_attack.then_some("MainHandAttack"),
                Some(speed),
            );
            passes[1] = eval_hand_pass(ctx, Some(&offhand), Some("OffHandAttack"), Some(speed));
        }
    }
    passes
}

/// Hits per second for ailment stack potential (`CalcOffence.lua:5257-5261`).
pub(super) fn ailment_hit_rate(hand: &HandResult) -> f64 {
    hit_rate(
        hand.cooldown,
        (hand.speed, hand.hit_speed),
        (hand.hit_time, hand.hit_time_override),
    )
}

#[cfg(test)]
mod tests {
    use super::{HitTimingInput, combined_hit_timing, combined_speed};
    use crate::calc::skill::SkillSetup;

    #[test]
    fn dual_wield_hit_timing_uses_the_combined_attack_time() {
        let mut setup = SkillSetup::default();
        setup.data.insert("hitTimeMultiplier".to_owned(), 2.0);
        let input = HitTimingInput {
            time: 0.5,
            cooldown: None,
            is_attack: true,
            channel_release: false,
            tick_rate: 30.0,
        };
        // A main hand with 2 attacks per second and an off hand with 1 attack per second.
        let speed = combined_speed(2.0, 1.0);
        let timing = combined_hit_timing(&setup, input, speed);
        let time = timing.map_or_default(|t| t.time);
        let hit_speed = timing.map_or_default(|t| t.speed);
        assert!((time - 1.5).abs() < 1e-9, "{time}");
        assert!((hit_speed - 1.0 / 1.5).abs() < 1e-9, "{hit_speed}");
    }
}
