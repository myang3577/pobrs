//! Skill timing and area: `Repeats`, `Cooldown`, `StoredUses`, `Duration`, `DurationMod`,
//! `AreaOfEffectMod`, `AreaOfEffectRadius`, and `AreaOfEffectRadiusMetres`.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

use super::SERVER_TICK_RATE;
use super::skill::MainSkill;
use crate::calc::buffs::gems::GemEffect;
use crate::calc::modlib::{modifier, skill_data_flag, skill_data_num, value};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const BUFF_EXPIRATION_SLOW_CAP: f64 = 0.25;

/// Duration multiplier of debuffs on the enemy, such as ailments (`debuffDurationMult`).
pub(super) fn debuff_duration_mult(env: &Env<'_>, cfg: &EvalConfig) -> f64 {
    1.0 / modifier(&env.enemy_db, cfg, &["BuffExpireFaster"]).max(BUFF_EXPIRATION_SLOW_CAP)
}

/// Timing values that the cost per second needs.
pub(super) struct Timing {
    pub(super) repeats: f64,
    pub(super) cooldown: Option<f64>,
}

/// Hits per second: `HitSpeed` when the skill sets it, else `Speed`
/// (`globalOutput.HitSpeed or globalOutput.Speed`, `CalcOffence.lua:3342`).
pub(super) fn hit_rate(out: &Poe1CalcOutput) -> f64 {
    out.stats
        .get("HitSpeed")
        .copied()
        .unwrap_or_else(|| out.stat("Speed"))
}

/// Final `skillData.dpsMultiplier` (`CalcOffence.lua:2521`): the skill's own multiplier (or the
/// hit time override's stage count) times the "DPS" modifiers. Hits, leech, culling, and ailments
/// all use this value.
pub(super) fn dps_multiplier(skill: &MainSkill<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let base = skill_data_num(db, cfg, "dpsMultiplier").unwrap_or(1.0);
    let stages = hit_time_override(skill, db, cfg).map_or(1.0, |over| over.stages);
    base * stages * (1.0 + db.sum(ModType::Inc, &["DPS"], cfg) / 100.0) * db.more(&["DPS"], cfg)
}

/// `calcAreaMod`: the area modifier in whole percent steps.
fn area_mod(inc: f64, more: f64) -> f64 {
    let base = (inc * 100.0).round();
    let finished = (more.max(0.0) * 100.0).round();
    let percent = base * finished / 100.0;
    let percent = if percent >= 0.0 {
        percent.floor()
    } else {
        percent.ceil()
    };
    percent.max(0.0) / 100.0
}

fn calc_radius(base_radius: f64, area_mod: f64, radius_mod: f64) -> f64 {
    let radius_pct = ((100.0 * area_mod.sqrt()).floor() * radius_mod).floor();
    (base_radius * radius_pct / 100.0).floor()
}

fn can_repeat(skill: &MainSkill<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> bool {
    const EXCLUDE: [&str; 5] = [
        "Instant",
        "Channel",
        "Triggered",
        "Retaliation",
        "NonRepeatable",
    ];
    !db.flag(&["CannotRepeat"], cfg)
        && (skill.is_attack() || skill.has_type("Spell"))
        && !EXCLUDE.iter().any(|t| skill.has_type(t))
}

fn calc_duration(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let duration_mod = modifier(db, cfg, &["Duration", "PrimaryDuration"]).max(0.0);
    out.set("DurationMod", duration_mod);
    let duration_base = skill_data_num(db, cfg, "duration").unwrap_or(0.0)
        + db.sum(ModType::Base, &["Duration", "PrimaryDuration"], cfg);
    if duration_base <= 0.0 {
        return;
    }
    let _ = skill;
    let debuff = skill_data_flag(db, cfg, "debuff");
    let debuff_mult = if debuff {
        debuff_duration_mult(env, cfg)
    } else {
        1.0
    };
    let dur = duration_base * duration_mod * debuff_mult;
    out.set(
        "Duration",
        (dur * SERVER_TICK_RATE).ceil() / SERVER_TICK_RATE,
    );
}

fn calc_area(skill: &MainSkill<'_>, db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    let radius_base = skill_data_num(db, cfg, "radius");
    // Aura mines need the area modifier for their aura radius (`CalcOffence.lua:1191`).
    let aura_mine = skill.has_type("RemoteMined") && skill.has_type("Aura");
    if !(skill.has_type("Area") || radius_base.is_some() || aura_mine) {
        return;
    }
    let inc = 1.0 + db.sum(ModType::Inc, &["AreaOfEffect", "AreaOfEffectPrimary"], cfg) / 100.0;
    let more = db.more(&["AreaOfEffect", "AreaOfEffectPrimary"], cfg);
    let aoe_mod = area_mod(inc, more);
    out.set("AreaOfEffectMod", aoe_mod);
    if let Some(radius) = radius_base {
        let extra = skill_data_num(db, cfg, "radiusExtra").unwrap_or(0.0);
        let total_base = radius + extra + db.sum(ModType::Base, &["AreaOfEffect"], cfg);
        let radius_mod = modifier(db, cfg, &["AreaOfEffectRadius"]);
        let final_radius = calc_radius(total_base, aoe_mod, radius_mod);
        out.set("AreaOfEffectRadius", final_radius);
        out.set("AreaOfEffectRadiusMetres", final_radius / 10.0);
    }
}

pub(super) fn raw_cooldown(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> Option<f64> {
    let added = db.sum(ModType::Base, &["CooldownRecovery"], cfg);
    let base = skill.level.and_then(|l| l.cooldown);
    if base.is_none() && added == 0.0 {
        return None;
    }
    let overridden = db
        .override_val(&["CooldownRecovery"], cfg)
        .and_then(|v| v.as_number());
    Some(overridden.unwrap_or_else(|| {
        let recovery = modifier(db, cfg, &["CooldownRecovery"]);
        if recovery <= 0.0 {
            f64::INFINITY
        } else {
            (base.unwrap_or_default() + added) / recovery
        }
    }))
}

pub(super) fn calc_cooldown(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> Option<f64> {
    let raw = raw_cooldown(skill, db, cfg)?;
    let has_stored_uses = skill
        .level
        .and_then(|l| l.stored_uses)
        .is_some_and(|u| u > 1)
        || skill_data_num(db, cfg, "VaalStoredUses").is_some_and(|u| u > 1.0)
        || db.sum(ModType::Base, &["AdditionalCooldownUses"], cfg) > 0.0;
    let value = if has_stored_uses {
        raw
    } else {
        tick_round(raw)
    };
    Some(value)
}

/// Skills that trigger themselves and have no other trigger source (`calcs.triggers` handlers
/// for "automation" and "tempest shield", `globalTrigger`).
const SELF_TRIGGERED: [&str; 2] = ["Automation", "Tempest Shield"];

/// The Automation skill itself skips the effective source rate, so it is never triggered
/// (`CalcTriggers.lua:1260-1262,887-893`).
const NEVER_TRIGGERED: &str = "Automation";

/// Rounds a duration up to the next server tick.
pub(super) fn tick_round(seconds: f64) -> f64 {
    (seconds * SERVER_TICK_RATE).ceil() / SERVER_TICK_RATE
}

/// Trigger keys of a skill that has no other trigger source (`defaultTriggerHandler` with
/// `source` as the skill itself). Self-triggered skills and the Automation support are handled.
/// Triggers that need the rate of another skill are not calculated.
///
/// Returns the trigger rate when it replaces the speed of the skill (`CalcTriggers.lua:895-898`).
pub(super) fn trigger_rate(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    cooldown: Option<f64>,
    out: &mut Poe1CalcOutput,
) -> Option<f64> {
    if let Some(support) = skill.trigger_support() {
        return (support.skill.name == "Automation")
            .then(|| automation_trigger(env, skill, support, db, cfg, out))
            .flatten();
    }
    let cooldown = cooldown.filter(|c| c.is_finite() && *c > 0.0)?;
    if !SELF_TRIGGERED.contains(&skill.skill.name.as_str()) {
        return None;
    }
    let cap = 1.0 / cooldown;
    out.set("TriggerTime", cooldown);
    out.set("TriggerRateCap", cap);
    // Without a source skill, the effective source rate is the cap (`CalcTriggers.lua:716-722`).
    let rate = if skill.skill.name == NEVER_TRIGGERED {
        0.0
    } else {
        cap
    };
    out.set("EffectiveSourceRate", cap);
    out.set("SkillTriggerRate", rate);
    out.set("Speed", rate);
    if rate > 0.0 {
        out.set("Time", 1.0 / rate);
    }
    Some(rate)
}

/// The Automation support triggers the skill every cooldown of the trigger or of the skill,
/// whichever is longer (`globalTrigger`). The cooldown of the trigger is the one of the
/// Automation skill.
fn automation_trigger(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    support: &GemEffect<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> Option<f64> {
    let trigger = GemEffect {
        skill: env.data.skill_by_id("Automation")?,
        ..support.clone()
    };
    let trigger_cd = trigger.level_def()?.cooldown.unwrap_or(0.0);
    let recovery = modifier(db, cfg, &["CooldownRecovery"]);
    if recovery <= 0.0 {
        return None;
    }
    let overridden = db
        .override_val(&["CooldownRecovery"], cfg)
        .and_then(|v| v.as_number());
    let action = if let Some(value) = overridden {
        tick_round(value)
    } else {
        let added = db.sum(ModType::Base, &["CooldownRecovery"], cfg);
        let own = skill.level.and_then(|l| l.cooldown).unwrap_or(0.0);
        tick_round(trigger_cd / recovery).max(tick_round((own + added) / recovery))
    };
    if action <= 0.0 {
        return None;
    }
    let rate = 1.0 / action;
    for key in [
        "TriggerRateCap",
        "EffectiveSourceRate",
        "SkillTriggerRate",
        "Speed",
    ] {
        out.set(key, rate);
    }
    for key in ["TriggerTime", "Time"] {
        out.set(key, action);
    }
    Some(rate)
}

fn repeat_damage_mod(src: &Mod, name: &str, value: f64) -> Mod {
    let mut m = Mod::number(name, ModType::More, value)
        .with_flags(src.flags)
        .with_keyword_flags(src.keyword_flags);
    m.source.clone_from(&src.source);
    m.tags.clone_from(&src.tags);
    m
}

fn collect_repeat_final(
    db: &ModDB<'_>,
    cfg: &EvalConfig,
    mode: &str,
    repeats: f64,
    added: &mut Vec<Mod>,
) -> (f64, f64) {
    let mut final_more_total = 1.0_f64;
    let mut more_total = 0.0_f64;
    let only_final = db.flag(&["OnlyFinalRepeat"], cfg);
    for tab in db.tabulate(Some(ModType::More), &["RepeatFinalDamage"], cfg) {
        if let Some(v) = tab.source_mod.value.as_number() {
            final_more_total *= 1.0 + v / 100.0;
            more_total += v;
            let scaled = if mode == "AVERAGE" && !only_final {
                v / repeats
            } else {
                v
            };
            added.push(repeat_damage_mod(&tab.source_mod, "Damage", scaled));
        }
    }
    (final_more_total, more_total)
}

fn collect_repeat_per_repeat(
    db: &ModDB<'_>,
    cfg: &EvalConfig,
    mode: &str,
    repeats: f64,
    final_more_total: f64,
    more_total: f64,
    added: &mut Vec<Mod>,
) {
    for tab in db.tabulate(Some(ModType::More), &["RepeatPerRepeatDamage"], cfg) {
        let Some(v) = tab.source_mod.value.as_number() else {
            continue;
        };
        let scaled = if mode != "AVERAGE" {
            v * (repeats - 1.0)
        } else if (final_more_total - 1.0).abs() > f64::EPSILON {
            ((100.0 + v * (repeats - 2.0) / 2.0) * (repeats - 1.0)
                + (100.0 + v * (repeats - 1.0)) * final_more_total)
                / (repeats + more_total / 100.0)
                - 100.0
        } else {
            v * (repeats - 1.0) / 2.0
        };
        added.push(repeat_damage_mod(&tab.source_mod, "Damage", scaled));
    }
}

fn collect_repeat_indexed(
    db: &ModDB<'_>,
    cfg: &EvalConfig,
    mode: &str,
    repeats: f64,
    final_more_sum: f64,
    added: &mut Vec<Mod>,
) {
    let mut more_total = final_more_sum;
    let mut last_mod: Option<Mod> = None;
    for (count, name) in [
        (2.0, "RepeatOneDamage"),
        (3.0, "RepeatTwoDamage"),
        (4.0, "RepeatThreeDamage"),
    ] {
        if count > repeats {
            break;
        }
        for tab in db.tabulate(Some(ModType::More), &[name], cfg) {
            let Some(v) = tab.source_mod.value.as_number() else {
                continue;
            };
            if mode == "AVERAGE" {
                more_total += v;
                last_mod = Some(tab.source_mod);
            } else if (count - repeats).abs() < f64::EPSILON {
                added.push(repeat_damage_mod(&tab.source_mod, "Damage", v));
            }
        }
    }
    if mode == "AVERAGE"
        && let Some(src) = last_mod
    {
        let avg_more =
            (more_total / repeats + 100.0) / (1.0 + final_more_sum / repeats / 100.0) - 100.0;
        added.push(repeat_damage_mod(&src, "Damage", avg_more));
    }
}

fn apply_repeat_damage_mods(env: &Env<'_>, db: &mut ModDB<'_>, cfg: &EvalConfig, repeats: f64) {
    let mode = env.config.text("repeatMode").unwrap_or("AVERAGE");
    if repeats <= 1.0 || mode == "NONE" {
        return;
    }
    let mut added = Vec::new();
    let (final_more_total, more_total) = collect_repeat_final(db, cfg, mode, repeats, &mut added);
    collect_repeat_per_repeat(
        db,
        cfg,
        mode,
        repeats,
        final_more_total,
        more_total,
        &mut added,
    );
    collect_repeat_indexed(db, cfg, mode, repeats, more_total, &mut added);
    let per_repeat = if mode == "AVERAGE" {
        (repeats - 1.0) / 2.0
    } else {
        repeats - 1.0
    };
    for entry in db.tabulate(Some(ModType::Inc), &["RepeatPerRepeatAreaOfEffect"], cfg) {
        let mut area = entry.source_mod;
        "AreaOfEffect".clone_into(&mut area.name);
        if let pob_core::mod_db::ModValue::Number(value) = &mut area.value {
            *value *= per_repeat;
            added.push(area);
        }
    }
    for m in added {
        db.add_mod(m);
    }
}

pub(super) fn calculate(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> Timing {
    let repeat_bonus = if can_repeat(skill, db, cfg) {
        db.sum(ModType::Base, &["RepeatCount"], cfg)
    } else {
        0.0
    };
    let repeats = 1.0 + repeat_bonus;
    out.set("Repeats", repeats);
    if repeats > 1.0 {
        out.set("RepeatCount", repeats);
        apply_repeat_damage_mods(env, db, cfg, repeats);
    }
    calc_duration(env, skill, db, cfg, out);
    if cfg.skill_part == Some(2)
        && matches!(skill.skill.id.as_str(), "Spark" | "SparkAltX" | "SparkAltY")
    {
        let hits = 1.0 + (out.stat("Duration") / 0.66).floor();
        db.add_mod(Mod::number("DPS", ModType::More, (hits - 1.0) * 100.0));
        out.set("SkillDPSMultiplier", hits);
    }
    calc_area(skill, db, cfg, out);
    if skill.has_type("Hex") || skill.has_type("Mark") {
        out.set("CurseEffectMod", modifier(db, cfg, &["CurseEffect"]));
    }
    let cooldown = calc_cooldown(skill, db, cfg);
    if let Some(cooldown) = cooldown {
        out.set("Cooldown", cooldown);
    }
    if let Some(base_uses) = skill.level.and_then(|l| l.stored_uses) {
        let additional = db.sum(
            ModType::Base,
            &["AdditionalCooldownUses", "AdditionalUses"],
            cfg,
        );
        out.set("StoredUses", f64::from(base_uses) + additional);
    }
    Timing { repeats, cooldown }
}

/// Skill id of Tornado of Elemental Turbulence.
const TORNADO_SKILL_ID: &str = "TornadoAltY";

/// Fixed hit time and stage count of a skill whose `preDamageFunc` sets `hitTimeOverride`
/// (`act_dex.lua` Tornado of Elemental Turbulence: `damageInterval` and one hit per tornado).
pub(super) struct HitTimeOverride {
    pub(super) hit_time: f64,
    pub(super) stages: f64,
}

/// Returns the hit time override of the main skill. `CalcActiveSkill.lua:686` uses the maximum
/// stage count when the gem has no stage count, which is the only case the build XML parser
/// exposes.
pub(super) fn hit_time_override(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> Option<HitTimeOverride> {
    if skill.skill.id != TORNADO_SKILL_ID {
        return None;
    }
    let hit_time = skill_data_num(db, cfg, "damageInterval").filter(|time| *time > 0.0)?;
    let stages = db.sum(
        ModType::Base,
        &["Multiplier:TornadoofElementalTurbulenceMaxStages"],
        cfg,
    );
    Some(HitTimeOverride {
        hit_time,
        stages: stages.max(1.0),
    })
}

const DETONATION_RADIUS_BASE: f64 = 60.0;
const AURA_RADIUS_BASE: f64 = 35.0;
/// Throwing mines takes this much longer for each additional mine thrown.
const EXTRA_THROW_TIME: f64 = 0.1;

/// Sets the mine outputs of a mine skill (`CalcOffence.lua:1352-1412`). Returns the time that
/// one mine takes (`timeOverride`), or `None` for a skill that is not a mine.
pub(super) fn mine_time(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    action_speed: f64,
    cooldown: Option<f64>,
    out: &mut Poe1CalcOutput,
) -> Option<f64> {
    if !skill.has_type("RemoteMined") {
        return None;
    }
    let mut base_speed = 1.0 / db.sum(ModType::Base, &["MineLayingTime"], cfg);
    let time_mod = modifier(db, cfg, &["SkillMineThrowingTime"]);
    if time_mod > 0.0 {
        base_speed /= time_mod;
    }
    let mut speed = base_speed * modifier(db, cfg, &["MineLayingSpeed"]) * action_speed;
    let throw_count = if cooldown.is_some() {
        1.0
    } else {
        value(db, cfg, "MineThrowCount")
    };
    let throw_count = db
        .override_val(&["MineThrowCount"], cfg)
        .and_then(|v| v.as_number())
        .unwrap_or(throw_count);
    out.set("MineThrowCount", throw_count);
    if throw_count >= 1.0 {
        speed /= 1.0 + (throw_count - 1.0) * EXTRA_THROW_TIME;
    }
    speed = speed.min(SERVER_TICK_RATE);
    let laying_time = 1.0 / speed;
    out.set("MineLayingSpeed", speed);
    out.set("MineLayingTime", laying_time);

    let inc = 1.0 + db.sum(ModType::Inc, &["MineDetonationAreaOfEffect"], cfg) / 100.0;
    let more = db.more(&["MineDetonationAreaOfEffect"], cfg);
    let detonation = calc_radius(DETONATION_RADIUS_BASE, area_mod(inc, more), 1.0);
    out.set("MineDetonationRadius", detonation);
    out.set("MineDetonationRadiusMetre", detonation / 10.0);
    if skill.has_type("Aura") {
        let aura = calc_radius(AURA_RADIUS_BASE, out.stat("AreaOfEffectMod"), 1.0);
        out.set("MineAuraRadius", aura);
        out.set("MineAuraRadiusMetre", aura / 10.0);
    }
    Some(laying_time / throw_count)
}

#[cfg(test)]
mod hit_rate_tests {
    use super::*;

    #[test]
    fn hit_rate_prefers_hit_speed_over_speed() {
        let mut out = Poe1CalcOutput::default();
        out.set("Speed", 2.0);
        assert_eq!(hit_rate(&out), 2.0);
        out.set("HitSpeed", 4.0);
        assert_eq!(hit_rate(&out), 4.0);
    }
}
