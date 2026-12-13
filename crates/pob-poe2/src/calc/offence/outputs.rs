//! Output of the main skill: hand stats, base damage, hit stats, repeats, burst, and costs.

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

use super::mechanics::skill_cooldown;
use super::{
    CombinedHandStats, HandResult, burst, costs, extra, has_normal_speed, hit,
    hit::stats as hit_stats, skill_stats,
};
use crate::calc::breakdown::calcs;
use crate::calc::breakdown::calcs::offence::durations::{SkillCooldown, SkillDurations};
use crate::calc::damage::{Damage, Enemy, TYPES};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::{self, MainSkill, SkillSetup};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::SkillLevelDef;

/// Base damage before and after conversion and gain. `prefix` names the output table, such as
/// `MainHand.`.
pub(super) fn record_base_damage(
    out: &mut CalcOutput,
    prefix: &str,
    base: &Damage,
    summed: &Damage,
) {
    TYPES
        .iter()
        .zip(base.iter().zip(summed.iter()))
        .for_each(|(kind, (raw, conv))| {
            out.set(&format!("{prefix}{kind}MinBase"), raw.0);
            out.set(&format!("{prefix}{kind}MaxBase"), raw.1);
            out.set(&format!("{prefix}{kind}SummedMinBase"), conv.0);
            out.set(&format!("{prefix}{kind}SummedMaxBase"), conv.1);
        });
}

fn record_hand_outputs(inp: &SkillOutputs<'_>, o: &mut CalcOutput) {
    let (db, passes, comb) = (inp.db, inp.passes, inp.comb);
    o.set("HitChance", comb.hit_chance);
    o.set("AccuracyHitChance", comb.acc_hit_chance);
    if let Some(uncapped) = passes[0].uncapped_acc_hit {
        o.set("AccuracyHitChanceUncapped", uncapped);
    }
    o.set("Speed", comb.speed);
    o.set(
        "Time",
        if comb.speed > 0.0 {
            1.0 / comb.speed
        } else {
            0.0
        },
    );
    if let (Some(speed), Some(time)) = (comb.hit_speed, comb.hit_time) {
        o.set("HitSpeed", speed);
        o.set("HitTime", time);
    }
    if let Some(cd) = passes[0].skill_cooldown {
        o.set("Cooldown", cd);
    }
    if !inp.is_attack && has_normal_speed(inp.main.skill, inp.setup) {
        o.set("CastRate", comb.cast_rate);
    }
    o.set("CritChance", comb.crit_chance);
    o.set("CritMultiplier", comb.crit_multiplier);
    // Upstream writes these of an attack in the output of each weapon only.
    if !inp.is_attack {
        o.set(
            "Accuracy",
            db.combine(&["Accuracy"], &passes[0].cfg).floor().max(0.0),
        );
        o.set(
            "CritEffect",
            1.0 + comb.crit_chance / 100.0 * (comb.crit_multiplier - 1.0),
        );
        o.set("AverageHit", comb.average_hit);
        record_base_damage(o, "", &passes[0].base_dmg, &passes[0].summed_dmg);
    }
    if let Some(explosion) = inp.setup.monster_explosion {
        o.set("ExplodeChance", explosion.chance);
        let share = comb.average_hit / explosion.monster_life * 100.0;
        o.set("AverageHitToMonsterLifePercentage", share);
    }
    if let Some(r) = passes[0].reload {
        o.set("FiringRate", r.firing_rate);
        o.set("BoltCount", r.bolt_count);
        o.set("EffectiveBoltCount", r.effective_bolt_count);
        o.set("TotalFiringTime", r.total_firing_time);
        o.set("ReloadRate", r.reload_rate);
        o.set("ReloadTime", r.reload_time);
        o.set("EffectiveReloadTime", r.effective_reload_time);
        o.set("ChanceToNotConsumeAmmo", r.chance_no_consume);
        o.set("ChanceToReloadInstantly", r.chance_instant);
    }
    o.set("AverageDamage", comb.average_damage);
    o.set("TotalDPS", comb.total_dps);
}

/// Sets the repeat, burst, and cost outputs of the main skill.
fn record_burst_and_costs(
    o: &mut CalcOutput,
    db: &ModDB<'_>,
    setup: &SkillSetup,
    cost_def: Option<&SkillLevelDef>,
    passes: &[HandResult],
    comb: &CombinedHandStats,
    (cast_time, hand_passes): (Option<f64>, bool),
) {
    burst::record(
        &burst::BurstInput {
            db,
            cfg: &passes[0].cfg,
            types: &setup.types,
            data: &setup.data,
            average_damage: comb.average_damage,
            cast_time,
            hand_passes,
        },
        o,
    );
    let cost_input = costs::CostInput {
        db,
        cfg: &passes[0].cfg,
        gem_cost: cost_def.map(|l| &l.cost),
        speed: comb.speed,
        cooldown: passes[0].skill_cooldown,
        totem: setup.skill_flags.contains("totem"),
        use_kind: if setup.data.get("triggered").is_some_and(|v| *v != 0.0) {
            "trigger"
        } else if setup.skill_flags.contains("attack") {
            "attack"
        } else {
            "cast"
        },
    };
    costs::calculate(&cost_input, o);
}

/// Inputs of the outputs of the main skill.
pub(super) struct SkillOutputs<'a> {
    pub env: &'a Env<'a>,
    pub db: &'a ModDB<'a>,
    pub main: &'a MainSkill<'a>,
    pub setup: &'a SkillSetup,
    pub enemy: &'a Enemy<'a>,
    pub constants: &'a Poe2Constants,
    pub cost_def: Option<&'a SkillLevelDef>,
    /// Level data of the skill at its level.
    pub level_def: Option<&'a SkillLevelDef>,
    pub passes: &'a [HandResult],
    pub comb: &'a CombinedHandStats,
    pub is_attack: bool,
    pub combines_hits: bool,
    pub show_average: bool,
}

impl SkillOutputs<'_> {
    pub(super) fn hit_stats(&self) -> hit_stats::HitStatsInput<'_> {
        hit_stats::HitStatsInput {
            env: self.env,
            db: self.db,
            setup: self.setup,
            constants: self.constants,
            passes: self.passes,
            comb: self.comb,
            is_attack: self.is_attack,
            combines_hits: self.combines_hits,
            show_average: self.show_average,
        }
    }
}

/// Gem level of the main skill: the level of the gem, which the skill has, with the level
/// modifiers, also past the levels that the skill has (`SkillsTab.lua:1370`,
/// `CalcActiveSkill.lua:791-816`, `CalcPerform.lua:3716-3727`).
fn gem_level(inp: &SkillOutputs<'_>) -> f64 {
    let level = skill::gem_level(inp.main.skill, inp.main.gem, 0.0);
    let bonus = inp.setup.level_bonus + inp.setup.support_level_bonus;
    (f64::from(level) + bonus).max(1.0)
}

/// Writes every output of the main skill that comes before the ailment and `DoT` stats.
/// Gem level and quality of the main skill (`CalcPerform.lua:3716-3727`). Upstream needs a source
/// gem instance, which the unarmed fallback attack does not have.
fn record_gem_stats(inp: &SkillOutputs<'_>, o: &mut CalcOutput) {
    if !inp.main.has_source() {
        return;
    }
    o.set_flag("GemHasLevel", true);
    o.set("GemLevel", gem_level(inp));
    let quality =
        inp.main.gem.and_then(|gem| gem.quality).unwrap_or(0) + inp.setup.support_quality_bonus;
    o.set("GemQuality", f64::from(quality));
}

/// Time and speed of a channelled skill (`CalcOffence.lua:3225`).
fn record_channel_stats(inp: &SkillOutputs<'_>, o: &mut CalcOutput) {
    let Some(multiplier) = inp.setup.data.get("channelTimeMultiplier") else {
        return;
    };
    let min_time = inp.setup.data.get("minChannelTime").copied().unwrap_or(0.0);
    // Upstream calculates the channel time of an attack again after the limits of its speed.
    let speed = if inp.is_attack {
        inp.comb.speed
    } else {
        inp.comb.cast_rate
    };
    o.set("ChannelTime", (multiplier / speed).max(min_time));
    o.set("ChannelSpeed", speed);
}

pub(super) fn record(inp: &SkillOutputs<'_>, o: &mut CalcOutput) {
    record_gem_stats(inp, o);
    record_channel_stats(inp, o);
    record_hand_outputs(inp, o);
    record_cooldown_uses_and_detonation(inp, o);
    record_burst_and_costs(
        o,
        inp.db,
        inp.setup,
        inp.cost_def,
        inp.passes,
        inp.comb,
        (inp.main.skill.cast_time, inp.is_attack),
    );
    hit_stats::record(&inp.hit_stats(), o);
    skill_stats::record(inp.env, inp.db, &inp.passes[0].cfg, inp.setup, o);
    inp.passes[0].exerted.record(o);
    if let Some(mut b) = o.breakdowns.take() {
        let cfg = &inp.passes[0].cfg;
        let flags = (
            inp.db
                .flag(&["MaxBoostedUptimeRatio", "MaxEmpoweredUptimeRatio"], cfg),
            inp.db.flag(&["MaxBoostedUptimeRatio"], cfg),
        );
        calcs::offence::warcries::uptimes(&mut b, o, flags);
        if inp.env.mode.buffs() {
            calcs::offence::warcries::empowering_counts(&mut b, &inp.env.warcries.empowering);
        }
        o.breakdowns = Some(b);
    }
    extra::record(
        &extra::ExtraOffenceInput {
            env: inp.env,
            db: inp.db,
            setup: inp.setup,
            enemy: inp.enemy,
            constants: inp.constants,
            passes: inp.passes,
            comb: inp.comb,
            is_attack: inp.is_attack,
        },
        o,
    );
    if let Some(gem) = inp.main.gem {
        o.set_flag("GemHasLevel", true);
        o.set("GemLevel", gem_level(inp));
        let base_q = f64::from(gem.quality.unwrap_or(0) + inp.setup.support_quality_bonus);
        let bonus_q = inp.db.sum(
            ModType::Base,
            &["GemQuality", "GemGlobalQuality", "GemSupportQuality"],
            &inp.passes[0].cfg,
        );
        o.set("GemQuality", base_q + bonus_q);
    }
    if o.breakdowns.is_some() && inp.main.has_source() {
        gem_breakdowns(inp, o);
    }
    hit::hands::record(&inp.hit_stats(), o);
    record_limits_and_flasks(inp, o);
}

/// `breakdown.GemLevel` and `breakdown.GemQuality` of the main skill.
fn gem_breakdowns(inp: &SkillOutputs<'_>, o: &mut CalcOutput) {
    let cfg = &inp.passes[0].cfg;
    let sum = |name: &str| inp.db.sum(ModType::Base, &[name], cfg);
    let total = |name: &str| o.number(name).unwrap_or(0.0);
    let gem = inp.main.gem.filter(|_| !inp.main.granted_by_support);
    let level = calcs::defence::gem::GemLevel {
        // A skill without its own gem, such as one that a support grants, has the level of the
        // gem that it inherits as its `GemLevel` (`CalcPerform.lua:3720`).
        gem: gem.map_or_else(
            || total("GemLevel"),
            |gem| f64::from(gem.level.unwrap_or(1)),
        ),
        support: inp.setup.support_level_bonus,
        items: inp.setup.global_level_bonus,
        corruption: sum("GemCorruptionLevel"),
        inherits: gem.is_none(),
        total: total("GemLevel"),
    };
    // The global quality bonus is part of the quality of every gem.
    let global = sum("GemGlobalQuality")
        + inp
            .env
            .db
            .sum(ModType::Base, &["ActiveGemQuality"], &EvalConfig::default())
            .round();
    let quality = inp
        .main
        .gem
        .and_then(|gem| gem.quality)
        .map_or(0.0, f64::from);
    let parts = [
        (quality - global).max(0.0) + sum("GemQuality"),
        f64::from(inp.setup.support_quality_bonus) + sum("GemSupportQuality"),
        global,
    ];
    let quality_total = total("GemQuality");
    if let Some(b) = o.breakdown() {
        calcs::defence::gem::level(b, &level);
        calcs::defence::gem::quality(b, parts, quality_total);
    }
}

/// Trap and mine limits and flask values. Upstream writes them after the early return for a
/// disabled skill, so a disabled main skill has none of them (`CalcOffence.lua:906-915`).
fn record_limits_and_flasks(inp: &SkillOutputs<'_>, o: &mut CalcOutput) {
    let cfg = &inp.passes[0].cfg;
    for name in ["ActiveTrapLimit", "ActiveMineLimit"] {
        o.set(name, inp.db.sum(ModType::Base, &[name], cfg));
    }
    if let Some(recovery) = inp.env.gear.life_flask_recovery {
        o.set("LifeFlaskRecovery", recovery);
    }
    for (key, value) in &inp.env.gear.flask_max_charges {
        o.set(key, *value);
    }
}

fn record_cooldown_uses_and_detonation(inp: &SkillOutputs<'_>, o: &mut CalcOutput) {
    let cfg = &inp.passes[0].cfg;
    if let Some(cd) = inp.passes[0].skill_cooldown {
        let no_cd = inp
            .db
            .sum(ModType::Base, &["CooldownChanceNotConsume"], cfg)
            .clamp(0.0, 1.0);
        let eff = if inp.env.config.text("cooldownMode") == Some("AVERAGE") && no_cd > 0.0 {
            cd * (1.0 - no_cd)
        } else {
            cd
        };
        o.set("EffectiveCooldown", eff);
    }
    if let Some(uses) = inp.setup.data.get("storedUses") {
        let extra = inp.db.sum(ModType::Base, &["AdditionalCooldownUses"], cfg);
        o.set("StoredUses", uses + extra);
    }
    if inp.setup.types.contains("DetonatesAfterTime") {
        let base = inp.db.sum(ModType::Base, &["DetonationTime"], cfg);
        let inc = 1.0 + inp.db.sum(ModType::Inc, &["DetonationTime"], cfg) / 100.0;
        let more = inp.db.more(&["DetonationTime"], cfg);
        o.set("DetonationTime", base * inc * more);
    }
    if let Some(mut b) = o.breakdowns.take() {
        let skill = SkillDurations {
            env: inp.env,
            db: inp.db,
            cfg,
            setup: inp.setup,
        };
        let level_def = inp.level_def;
        let tick = inp.env.misc.server_tick_rate;
        let cooldown =
            skill_cooldown(inp.db, cfg, inp.setup, level_def, tick).map(|cooldown| SkillCooldown {
                base: cooldown.base,
                rounded: cooldown.rounded,
            });
        calcs::offence::durations::cooldown(&mut b, &skill, cooldown, o);
        o.breakdowns = Some(b);
    }
}
