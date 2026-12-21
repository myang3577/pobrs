//! Skill timing, area, totems, traps, warcries, and triggers: `Repeats`, `Cooldown`,
//! `StoredUses`, `Duration`, `DurationMod`, `AreaOfEffect*`, `Totem*`, and `SkillTriggerRate`.

mod area;
mod duration;
mod fist_of_war;
pub(super) mod totems;
pub(super) mod traps;
pub(super) mod trauma;
pub(super) mod triggers;
pub(super) mod warcry;

use crate::calc::offense::skill::groups::skill_groups;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

pub(super) use self::area::{calculate as update_area, tertiary_radii};
pub(super) use self::duration::raw_duration;
use super::skill::MainSkill;
use crate::calc::breakdown::calcs::offense::hit as breakdown;
use crate::calc::breakdown::calcs::offense::skill_stats;
use crate::calc::buffs::gems;
use crate::calc::modlib::{modifier, skill_data_flag, skill_data_num};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Duration multiplier of debuffs on the enemy, such as ailments (`debuffDurationMult`).
pub(super) fn debuff_duration_mult(env: &Env<'_>, cfg: &EvalConfig) -> f64 {
    if !env.mode.effective() {
        return 1.0;
    }
    1.0 / modifier(&env.enemy_db, cfg, &["BuffExpireFaster"])
        .max(env.constants.misc.buff_expiration_slow_cap)
}

/// Timing values that the cost per second needs.
pub(super) struct Timing {
    pub(super) tick_rate: f64,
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

/// Final `skillData.dpsMultiplier` (`CalcOffence.lua:2521`): the multiplier of the skill times the
/// "DPS" modifiers. Hits, leech, culling, and ailments
/// all use this value.
pub(super) fn dps_multiplier(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let base = skill_data_num(db, cfg, "dpsMultiplier").unwrap_or(1.0);
    base * (1.0 + db.sum(ModType::Inc, &["DPS"], cfg) / 100.0) * db.more(&["DPS"], cfg)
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

/// Cooldown recovery factor.
fn cooldown_recovery(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    modifier(db, cfg, &["CooldownRecovery"])
}

pub(super) fn raw_cooldown(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> Option<f64> {
    let added = db.sum(ModType::Base, &["CooldownRecovery"], cfg);
    let base = skill_data_num(db, cfg, "cooldown").or_else(|| skill.level?.cooldown);
    if base.is_none() && added == 0.0 {
        return None;
    }
    let overridden = db
        .override_val(&["CooldownRecovery"], cfg)
        .and_then(|v| v.as_number());
    Some(overridden.unwrap_or_else(|| {
        let recovery = cooldown_recovery(db, cfg);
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
    tick_rate: f64,
) -> Option<f64> {
    let raw = raw_cooldown(skill, db, cfg)?;
    let has_stored_uses = skill.stored_uses().is_some_and(|u| u > 1)
        || skill_data_num(db, cfg, "VaalStoredUses").is_some_and(|u| u > 1.0)
        || db.sum(ModType::Base, &["AdditionalCooldownUses"], cfg) > 0.0;
    let value = if has_stored_uses {
        raw
    } else {
        tick_round(raw, tick_rate)
    };
    Some(value)
}

/// Rounds a duration up to the next server tick.
pub(super) fn tick_round(seconds: f64, tick_rate: f64) -> f64 {
    (seconds * tick_rate).ceil() / tick_rate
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
    if db.flag(&["FinalRepeatSumsDamage"], cfg) {
        let sum = (100.0 * repeats + more_total) / (1.0 + more_total / 100.0) - 100.0;
        added.push(Mod::number("Damage", ModType::More, sum).with_source("Final repeat"));
    }
    let (on_final, per_repeat) = if mode == "AVERAGE" {
        (1.0 / repeats, (repeats - 1.0) / 2.0)
    } else {
        (1.0, repeats - 1.0)
    };
    for (name, target, mod_type, scale) in [
        (
            "RepeatFinalAreaOfEffect",
            "AreaOfEffect",
            ModType::Inc,
            on_final,
        ),
        (
            "RepeatPerRepeatAreaOfEffect",
            "AreaOfEffect",
            ModType::Inc,
            per_repeat,
        ),
        (
            "RepeatFinalDoubleDamageChance",
            "DoubleDamageChance",
            ModType::Base,
            on_final,
        ),
    ] {
        for entry in db.tabulate(Some(mod_type), &[name], cfg) {
            let mut repeat = entry.source_mod;
            target.clone_into(&mut repeat.name);
            if let pob_core::mod_db::ModValue::Number(value) = &mut repeat.value {
                *value *= scale;
                added.push(repeat);
            }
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
    duration::calculate(env, skill, db, cfg, out);
    area::calculate(env, skill, db, cfg, out);
    if skill.has_type("Hex") || skill.has_type("Mark") {
        out.set("CurseEffectMod", modifier(db, cfg, &["CurseEffect"]));
        if let Some(b) = out.skill_breakdown() {
            skill_stats::set_mod(b, "CurseEffectMod", (db, cfg), &["CurseEffect"]);
        }
    }
    let tick_rate = env.constants.misc.server_tick_rate;
    let trap = skill.has_flag("trap");
    let (cooldown, key) = if trap {
        (
            traps::trap_cooldown(skill, db, cfg, tick_rate),
            "TrapCooldown",
        )
    } else {
        (calc_cooldown(skill, db, cfg, tick_rate), "Cooldown")
    };
    if let Some(cooldown) = cooldown {
        out.set(key, cooldown);
        cooldown_breakdown(skill, (db, cfg), (trap, cooldown), out);
    }
    warcry::record(env, skill, db, cfg, out);
    if let Some(base_uses) = skill.stored_uses() {
        let additional = db.sum(
            ModType::Base,
            &["AdditionalCooldownUses", "AdditionalUses"],
            cfg,
        );
        out.set("StoredUses", f64::from(base_uses) + additional);
        if let Some(b) = out.skill_breakdown() {
            pob_core::breakdown::offense::stored_uses(b, f64::from(base_uses), additional);
        }
    }
    duration::set_uptimes(skill, db, cfg, out);
    Timing {
        tick_rate,
        repeats,
        cooldown,
    }
}

/// `breakdown.TrapCooldown` or `breakdown.Cooldown` (`CalcOffence.lua:1309-1337`).
fn cooldown_breakdown(
    skill: &MainSkill<'_>,
    (db, cfg): (&dyn ModStore, &EvalConfig),
    (trap, cooldown): (bool, f64),
    out: &mut Poe1CalcOutput,
) {
    let Some(b) = out.skill_breakdown() else {
        return;
    };
    let inc = db.sum(ModType::Inc, &["CooldownRecovery"], cfg);
    let base = skill_data_num(db, cfg, "cooldown").or_else(|| skill.level?.cooldown);
    if trap {
        let base = skill_data_num(db, cfg, "trapCooldown")
            .or(base)
            .unwrap_or(4.0);
        skill_stats::trap_cooldown(b, (base, inc), cooldown);
        return;
    }
    let added = db.sum(ModType::Base, &["CooldownRecovery"], cfg);
    let stored = skill.stored_uses().is_some_and(|uses| uses > 1)
        || skill_data_num(db, cfg, "VaalStoredUses").is_some_and(|uses| uses > 1.0)
        || db.sum(ModType::Base, &["AdditionalCooldownUses"], cfg) > 0.0;
    skill_stats::cooldown(b, (base.unwrap_or(added), inc), !stored, cooldown);
}

/// Sets `HitTime` and `HitSpeed` of a skill that does not hit once for each use
/// (`CalcOffence.lua`, `hitTimeOverride` and `hitTimeMultiplier`).
pub(super) fn set_hit_time(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    if skill_data_flag(db, cfg, "triggeredOnDeath") {
        return;
    }
    let cooldown = out.stats.get("Cooldown").copied().unwrap_or(0.0);
    let time_override = skill_data_num(db, cfg, "hitTimeOverride");
    let multiplier = skill_data_num(db, cfg, "hitTimeMultiplier");
    let triggered = skill_data_flag(db, cfg, "triggered");
    let (time, interval) = if let Some(time) = time_override {
        (time, time)
    } else if let Some(multiplier) = multiplier {
        let never_triggers = triggered && out.stat("Speed") == 0.0;
        let time = if never_triggers {
            f64::INFINITY
        } else {
            out.stat("Time") * multiplier
        };
        let interval = if triggered {
            time.max(cooldown)
        } else {
            time + cooldown
        };
        (time, interval)
    } else {
        return;
    };
    out.set("HitTime", time);
    out.set("HitSpeed", 1.0 / interval);
    let attack_time = out.stat("Time");
    let cooldown = out.stats.get("Cooldown").copied();
    if let Some(b) = out.skill_breakdown() {
        breakdown::hit_speed(
            b,
            (time_override.is_some(), multiplier),
            (skill.is_attack(), triggered),
            (attack_time, time, cooldown, 1.0 / interval),
        );
    }
    let brand =
        skill.has_type("Brand") && !db.flag(&["UnlimitedBrandDuration"], &EvalConfig::default());
    if brand && skill_data_num(db, cfg, "hitTimeOverride").is_some() {
        out.set("BrandTicks", (out.stat("Duration") / time).floor());
    }
}

/// Frozen Sweep hits once per available Frozen Legion cooldown use. Returns the number of statues
/// that it waits for (`averageBurstHits`).
pub(super) fn frozen_sweep_timing(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> Option<f64> {
    let parent_id = match skill.skill.id.as_str() {
        "FrozenSweep" => "FrozenLegion",
        "FrozenSweepAltX" => "FrozenLegionAltX",
        _ => return None,
    };
    let (parent, _) = skill_groups(env.doc)
        .filter(|(_, group)| group.slot.as_deref().map(gems::effective_slot) == cfg.slot_name)
        .flat_map(|(_, group)| MainSkill::resolve_group_all(env, group))
        .find(|(candidate, _)| candidate.skill.id == parent_id)?;
    let parent_db = parent.mod_db(env);
    let parent_cfg = parent.config();
    if parent_db.flag(&["DisableSkill"], &parent_cfg)
        && !parent_db.flag(&["EnableSkill"], &parent_cfg)
    {
        return None;
    }
    let cooldown = raw_cooldown(&parent, &parent_db, &parent_cfg)?;
    let hit_time = tick_round(cooldown, env.constants.misc.server_tick_rate);
    out.set("Cooldown", hit_time);
    out.set("HitTime", hit_time);
    out.set("HitSpeed", 1.0 / hit_time);
    // Upstream sets the hit time as `hitTimeOverride` of Frozen Sweep.
    if let Some(b) = out.skill_breakdown() {
        breakdown::hit_speed(
            b,
            (true, None),
            (skill.is_attack(), false),
            (hit_time, hit_time, None, 1.0 / hit_time),
        );
    }
    if cfg.skill_part == Some(2) {
        let statues = super::skill_misc::stored_cooldown_uses(&parent, &parent_db, &parent_cfg);
        out.set("AverageBurstHits", statues);
        Some(statues)
    } else {
        Some(1.0)
    }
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
