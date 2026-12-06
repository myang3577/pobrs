//! Per-hand and offhand shield pass evaluation and dual-wield combination.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModType};
use pob_data_gen::game_data::SkillLevelDef;

use super::accuracy::{AttackAccuracy, HitChanceResult, attack_hit_chance, enemy_block_chance};
use super::burst;
use super::extra::{
    ExertedAttacks, HitTiming, HitTimingInput, exerted_attacks, hit_rate, hit_timing,
    warcry_cast_time,
};
use super::mechanics::{
    ReloadStats, SpeedInput, base_damage, compute_cooldown, crossbow_reload, eval_crit,
    is_self_cast, round_to, speed,
};
use super::skill_cfg::skill_cfg;
use crate::calc::damage::{self, Damage, Enemy, HitPass};
use crate::calc::items::Weapon;
use crate::calc::setup::Env;
use crate::calc::skill::{self, MainSkill, SkillSetup};

/// Evaluated offence stats for one weapon/spell hand pass.
#[derive(Debug, Clone)]
pub(super) struct HandResult {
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
}

pub(super) struct PassContext<'a> {
    pub env: &'a Env<'a>,
    pub db: &'a ModDB<'a>,
    pub main: &'a MainSkill<'a>,
    pub setup: &'a SkillSetup,
    pub level_def: Option<&'a SkillLevelDef>,
    pub group_slot: Option<&'a str>,
    pub enemy: &'a Enemy<'a>,
    pub action_speed: f64,
    pub tick_rate: f64,
    pub is_trap_or_mine: bool,
}

impl PassContext<'_> {
    /// Base crit chance of the skill: the stat set level row, else the skill level row.
    pub(super) fn skill_crit_chance(&self) -> Option<f64> {
        let level_def = self.level_def?;
        skill::base_crit_chance(self.main.skill, self.setup.stat_set_index, level_def.level)
    }

    /// Base damage multiplier of the skill: the stat set level row, else the skill level row.
    pub(super) fn skill_base_multiplier(&self) -> Option<f64> {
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
    skill_cooldown: Option<f64>,
    pass_cooldown: Option<f64>,
    reload: Option<ReloadStats>,
}

fn eval_hand_speed(
    ctx: &PassContext<'_>,
    cfg: &EvalConfig,
    weapon: Option<&Weapon>,
    is_attack: bool,
) -> HandSpeed {
    let cooldown = compute_cooldown(ctx.db, cfg, ctx.setup, ctx.level_def, ctx.tick_rate);
    if let Some(time) = ctx.setup.data.get("timeOverride").filter(|t| **t > 0.0) {
        // Upstream computes `globalOutput.Cooldown` before the pass loop, while `timeOverride`
        // skips the normal speed branch. Attacks use a separate pass output, so their pass
        // cooldown stays `None`, whereas spells share `globalOutput`.
        return HandSpeed {
            speed: 1.0 / time,
            skill_cooldown: cooldown,
            pass_cooldown: (!is_attack).then_some(cooldown).flatten(),
            reload: None,
        };
    }
    let repeats = 1.0 + ctx.db.sum(ModType::Base, &["RepeatCount"], cfg);
    let mut spd = speed(
        &SpeedInput {
            skill: ctx.main.skill,
            weapon,
            attack_multiplier: ctx.level_def.and_then(|l| l.attack_speed_multiplier),
            action_speed: ctx.action_speed,
            tick_rate: ctx.tick_rate,
            channelled: ctx.setup.types.contains("Channel"),
            self_cast: is_self_cast(ctx.setup),
            repeats,
        },
        ctx.db,
        cfg,
    );
    if cfg.base_flags.contains("warcry") {
        // Upstream applies the action speed in `calcWarcryCastTime` and again to self-cast
        // skills (`CalcOffence.lua:2977-2986`).
        spd = 1.0 / warcry_cast_time(ctx.db, cfg, ctx.setup, ctx.action_speed, ctx.tick_rate);
        if is_self_cast(ctx.setup) {
            spd *= ctx.action_speed;
        }
    }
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
        skill_cooldown: cooldown,
        pass_cooldown: cooldown,
        reload,
    }
}

/// The `DPS` multiplier of a hand: skill data, `DPS` more modifiers, seals, and grenades that
/// activate twice (`CalcOffence.lua:1281-1311`).
fn dps_multiplier(ctx: &PassContext<'_>, cfg: &EvalConfig) -> f64 {
    // Skills with a fixed hit time get no seal bonus (`CalcOffence.lua:1301`).
    let seal_more = ctx
        .main
        .skill
        .cast_time
        .filter(|_| !ctx.setup.data.contains_key("hitTimeOverride"))
        .and_then(|time| burst::seal_dps_more(ctx.db, cfg, time))
        .map_or(1.0, |percent| 1.0 + percent / 100.0);
    // Grenades that activate twice deal their damage again (`CalcOffence.lua:1281`).
    let grenade_more = if ctx.setup.types.contains("Grenade") {
        1.0 + ctx
            .db
            .sum(ModType::Base, &["GrenadeActivateTwice"], cfg)
            .min(100.0)
            / 100.0
    } else {
        1.0
    };
    // Upstream adds both as `DPS` more modifiers, and `ModDB:More` rounds the product of all
    // the modifiers of a stat to two decimals.
    let extra_more = seal_more * grenade_more;
    let dps_more = ctx.db.more(&["DPS"], cfg);
    let dps_more = if (extra_more - 1.0).abs() < f64::EPSILON {
        dps_more
    } else {
        round_to(dps_more * extra_more, 2)
    };
    ctx.setup.data.get("dpsMultiplier").copied().unwrap_or(1.0) * dps_more
}

/// Base, summed, and mitigated hit damage of a pass. The exerted attacks add their modifiers.
fn evaluate_hit_damage(
    ctx: &PassContext<'_>,
    cfg: &EvalConfig,
    weapon: Option<&Weapon>,
    exerted: &ExertedAttacks,
    crit_multiplier: f64,
) -> (Damage, Damage, HitPass) {
    let skill_base = base_damage(ctx.db, cfg, ctx.setup, ctx.skill_base_multiplier(), weapon);
    let dmg_db = damage_store(ctx.db, exerted);
    let physical_mode = ctx.env.config.text("physMode").unwrap_or("AVERAGE");
    let tables = damage::tables(&dmg_db, cfg, physical_mode);
    let summed = damage::summed(&skill_base, &tables);
    let modified = damage::modified(&dmg_db, cfg, &summed);
    let hits = damage::evaluate_hits(
        &dmg_db,
        cfg,
        ctx.enemy,
        &modified,
        crit_multiplier,
        ctx.is_trap_or_mine,
    );
    (skill_base, summed, hits)
}

pub(super) fn damage_store<'a>(db: &'a dyn ModStore, exerted: &ExertedAttacks) -> ModDB<'a> {
    let mut damage = ModDB::with_parent(db);
    for modifier in exerted.mods() {
        damage.add_mod(modifier);
    }
    damage
}

pub(super) fn crit_store(db: &dyn ModStore, uncapped: Option<f64>) -> ModDB<'_> {
    let mut hand_db = ModDB::with_parent(db);
    if let Some(uncapped) = uncapped
        && uncapped > 100.0
    {
        hand_db.add_mod(Mod::number(
            "Multiplier:ExcessHitChance",
            ModType::Base,
            round_to(uncapped - 100.0, 2),
        ));
    }
    hand_db
}

pub(super) fn eval_hand_pass(
    ctx: &PassContext<'_>,
    weapon: Option<&Weapon>,
    hand_cond: Option<&str>,
    exert_speed: Option<f64>,
) -> HandResult {
    let cfg = skill_cfg(
        ctx.env,
        ctx.main.skill,
        ctx.setup,
        weapon,
        hand_cond,
        ctx.group_slot.map(str::to_owned),
    );
    let is_attack = cfg.flags.contains(ModFlags::ATTACK);
    let hand_speed = eval_hand_speed(ctx, &cfg, weapon, is_attack);
    let spd = hand_speed.speed;
    let cooldown = hand_speed.pass_cooldown;
    let reload = hand_speed.reload;
    let time = if spd > 0.0 { 1.0 / spd } else { 0.0 };

    let hit_res = if is_attack {
        attack_hit_chance(ctx.env, ctx.db, &cfg)
    } else {
        let enemy_block = enemy_block_chance(ctx.env, ctx.db, &cfg, false);
        HitChanceResult {
            acc_hit: 100.0,
            hit_chance: 100.0 * (1.0 - enemy_block / 100.0),
            uncapped_acc_hit: None,
            accuracy: None,
            enemy_block,
        }
    };
    let hand_db = crit_store(ctx.db, hit_res.uncapped_acc_hit);
    // The crit chance of the skill level replaces the weapon crit chance
    // (`CalcOffence.lua:2540-2542`).
    let base_crit = if is_attack {
        ctx.skill_crit_chance()
            .unwrap_or_else(|| weapon.map_or(0.0, |w| w.crit_chance))
    } else {
        ctx.skill_crit_chance().unwrap_or(0.0)
    };
    let crit = eval_crit(ctx.env, &hand_db, &cfg, base_crit, hit_res.acc_hit);
    let (crit_chance, crit_multiplier) = (crit.chance, crit.multiplier);
    let acc_hit_chance = hit_res.acc_hit;
    let hit_chance = hit_res.hit_chance;

    let exerted = exerted_attacks(ctx, &cfg, exert_speed.unwrap_or(spd));
    let (skill_base, summed, hits) =
        evaluate_hit_damage(ctx, &cfg, weapon, &exerted, crit_multiplier);
    let average_hit = hits.crit_mitigated * crit_chance / 100.0
        + hits.normal_mitigated * (1.0 - crit_chance / 100.0);
    let average_damage = average_hit * hit_chance / 100.0;
    let dps_multiplier = dps_multiplier(ctx, &cfg);
    let channel_release = ctx.setup.skill_flags.contains("channelRelease")
        || is_attack && ctx.db.flag(&["TriggeredBySnipe"], &cfg);
    let timing_input = HitTimingInput {
        time,
        cooldown,
        is_attack,
        channel_release,
        tick_rate: ctx.tick_rate,
    };
    let timing = hit_timing(ctx.setup, &timing_input);
    let total_dps = average_damage * timing.map_or(spd, |t| t.speed) * dps_multiplier;

    HandResult {
        cfg,
        hits,
        acc_hit_chance,
        hit_chance,
        uncapped_acc_hit: hit_res.uncapped_acc_hit,
        accuracy: hit_res.accuracy,
        enemy_block: hit_res.enemy_block,
        speed: spd,
        cast_rate: spd,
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
    }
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
            cast_rate: spd,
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

/// Attack rate of a shield attack without a level `attackTime`.
const DEFAULT_SHIELD_ATTACK_RATE: f64 = 1.2;

pub(super) fn shield_weapon(
    setup: &SkillSetup,
    level_def: Option<&SkillLevelDef>,
    skill_crit_chance: Option<f64>,
) -> Weapon {
    let damage = ["Physical", "Fire", "Cold", "Lightning", "Chaos"]
        .into_iter()
        .map(|kind| {
            let min = setup
                .data
                .get(&format!("setOffHand{kind}Min"))
                .copied()
                .unwrap_or(0.0);
            let max = setup
                .data
                .get(&format!("setOffHand{kind}Max"))
                .copied()
                .unwrap_or(0.0);
            (min, max)
        })
        .collect();
    let crit_chance = setup
        .data
        .get("setOffHandBaseCritChance")
        .copied()
        .or_else(|| setup.data.get("CritChance").copied())
        .or(skill_crit_chance)
        .unwrap_or(0.0);
    let attack_rate = level_def
        .and_then(|l| l.attack_time)
        .filter(|ms| *ms > 0.0)
        .map_or(DEFAULT_SHIELD_ATTACK_RATE, |ms| 1000.0 / ms);
    Weapon {
        kind: "None".to_owned(),
        damage,
        crit_chance,
        attack_rate,
        range: 0.0,
        reload_time: None,
        accuracy: 0.0,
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
        if passes[0].exerted.has_cry() {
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
