//! Trigger rate calculations (`CalcTriggers.lua`): self-triggered skills, Automation,
//! Arcanist Brand, multi-spell rotation simulation, Triggerbots, and `TriggeredDamage`.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModType};

use super::super::costs;
use super::super::skill::MainSkill;
use super::{raw_cooldown, tick_round};
use crate::calc::buffs::gems::{self, GemEffect};
use crate::calc::modlib::{modifier, skill_data_flag, skill_data_num};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const SERVER_TICK_TIME: f64 = 0.033;

/// Skills that trigger themselves and have no other trigger source (`calcs.triggers` handlers
/// for "automation" and "tempest shield", `globalTrigger`).
const SELF_TRIGGERED: [&str; 2] = ["Automation", "Tempest Shield"];

/// The Automation skill itself skips the effective source rate, so it is never triggered
/// (`CalcTriggers.lua:1260-1262,887-893`).
const NEVER_TRIGGERED: &str = "Automation";

fn ceil_b(x: f64, base: f64) -> f64 {
    base * (x / base).ceil()
}

fn floor_b(x: f64, base: f64) -> f64 {
    base * (x / base).floor()
}

/// Converts `TriggeredDamage` INC/MORE modifiers into `Damage` modifiers
/// (`CalcTriggers.lua:24-31`).
fn add_trigger_damage_mods(db: &mut ModDB<'_>, source_cfg: &EvalConfig) {
    let mut added = Vec::new();
    for mod_type in [ModType::Inc, ModType::More] {
        for entry in db.tabulate(Some(mod_type), &["TriggeredDamage"], source_cfg) {
            if let Some(val) = entry.source_mod.value.as_number() {
                let mut m = Mod::number("Damage", mod_type, val)
                    .with_flags(entry.source_mod.flags)
                    .with_keyword_flags(entry.source_mod.keyword_flags);
                m.source.clone_from(&entry.source_mod.source);
                m.tags.clone_from(&entry.source_mod.tags);
                added.push(m);
            }
        }
    }
    for m in added {
        db.add_mod(m);
    }
}

struct RotationSkill {
    cd: f64,
    next_trig: f64,
    count: u32,
}

/// Simulates 1000 trigger activations across a rotation of skills (`CalcTriggers.lua:105-148`).
fn calc_multi_spell_rotation(
    cooldowns: &[f64],
    target_index: usize,
    source_rate: f64,
    chance: f64,
) -> f64 {
    if cooldowns.is_empty() || source_rate <= 0.0 || chance <= 0.0 {
        return 0.0;
    }
    let mut skills: Vec<RotationSkill> = cooldowns
        .iter()
        .map(|&cd| RotationSkill {
            cd,
            next_trig: 0.0,
            count: 0,
        })
        .collect();
    let trigger_increment = 1.0 / source_rate;
    let sim_time = trigger_increment * 1000.0;
    let skill_count = skills.len();
    let mut rotation_index = 0usize;
    let mut next_trigger = 0.0;
    while next_trigger < sim_time {
        let mut current = rotation_index;
        loop {
            if skills[current].next_trig <= next_trigger {
                skills[current].count += 1;
                skills[current].next_trig = ceil_b(
                    floor_b(next_trigger, SERVER_TICK_TIME) + skills[current].cd,
                    SERVER_TICK_TIME,
                );
                break;
            }
            current = (current + 1) % skill_count;
            if current == rotation_index {
                break;
            }
        }
        rotation_index = (rotation_index + 1) % skill_count;
        next_trigger += trigger_increment;
    }
    let count = f64::from(skills[target_index].count);
    if count <= 0.0 {
        return 0.0;
    }
    1.0 / (sim_time / count + (trigger_increment / chance * 100.0) - trigger_increment)
}

/// Trigger keys of a skill (`CalcTriggers.lua`). Handles self-triggered skills, Automation,
/// Cast when Damage Taken, Arcanist Brand, and Manaforged Arrows.
///
/// Returns the trigger rate when it replaces the speed of the skill (`CalcTriggers.lua:895-898`).
pub(in super::super) fn trigger_rate(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    cooldown: Option<f64>,
    out: &mut Poe1CalcOutput,
) -> Option<f64> {
    if let Some(support) = skill.trigger_support() {
        return match support.skill.name.as_str() {
            "Automation" => automation_trigger(env, skill, support, db, cfg, out),
            "Cast when Damage Taken" => cwdt_trigger(skill, support, db, cfg, out),
            "Arcanist Brand" => arcanist_brand_trigger(env, skill, db, cfg, out),
            "Manaforged Arrows" => manaforged_arrows_trigger(env, skill, support, db, cfg, out),
            _ => None,
        };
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
    add_trigger_damage_mods(db, cfg);
    Some(rate)
}

/// The Automation support triggers the skill every cooldown of the trigger or of the skill,
/// whichever is longer (`globalTrigger`).
fn automation_trigger(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    support: &GemEffect<'_>,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> Option<f64> {
    let trigger = GemEffect {
        skill: env.data.skill_by_id("Automation")?,
        ..support.clone()
    };
    let trigger_cd = trigger.level_def()?.cooldown.unwrap_or(0.0);
    global_trigger(skill, trigger_cd, db, cfg, out)
}

/// Cast when Damage Taken triggers a spell every support cooldown after enough damage taken
/// (`CalcTriggers.lua:1203-1217`). Skills without `triggeredByDamageTaken` are not triggered.
fn cwdt_trigger(
    skill: &MainSkill<'_>,
    support: &GemEffect<'_>,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> Option<f64> {
    let base = skill_data_num(db, cfg, "triggeredByDamageTaken")?;
    // Upstream evaluates the threshold modifier with a nil skill config.
    let threshold = modifier(db, &EvalConfig::default(), &["CWDTThreshold"]);
    out.set("CWDTThreshold", base * threshold);
    let trigger_cd = support.level_def()?.cooldown.unwrap_or(0.0);
    global_trigger(skill, trigger_cd, db, cfg, out)
}

/// Cooldown of the triggered skill itself (`skillData.cooldown`).
fn own_cooldown(skill: &MainSkill<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    skill_data_num(db, cfg, "cooldown")
        .or_else(|| skill.level.and_then(|l| l.cooldown))
        .unwrap_or(0.0)
}

/// Trigger keys of a skill with no source skill (`globalTrigger`, `CalcTriggers.lua:600-690`):
/// the skill triggers every cooldown of the trigger or of the skill, whichever is longer.
fn global_trigger(
    skill: &MainSkill<'_>,
    trigger_cd: f64,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> Option<f64> {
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
        let own = own_cooldown(skill, db, cfg);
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
    add_trigger_damage_mods(db, cfg);
    Some(rate)
}

fn collect_brand_triggered<'a>(
    env: &Env<'a>,
    skills: Vec<MainSkill<'a>>,
    out: &mut Vec<MainSkill<'a>>,
) {
    for candidate in skills {
        let cand_db = candidate.mod_db(env);
        let cand_cfg = candidate.config();
        if skill_data_flag(&cand_db, &cand_cfg, "triggeredByBrand") {
            out.push(candidate);
        }
    }
}

/// Finds the Arcanist Brand active skill and all brand-triggered skills in its socket group.
fn arcanist_brand_group<'a>(
    env: &Env<'a>,
    skill: &MainSkill<'a>,
) -> Option<(MainSkill<'a>, Vec<MainSkill<'a>>)> {
    let set = gems::active_skill_set(env.doc)?;
    let use_second = gems::use_second_weapon_set(env.doc);
    let mut source = None;
    let mut triggered = Vec::new();
    for group in set
        .groups
        .iter()
        .filter(|g| g.enabled && gems::slot_in_active_set(g.slot.as_deref(), use_second))
    {
        let group_skills: Vec<MainSkill<'a>> = MainSkill::resolve_group_all(env, group)
            .into_iter()
            .map(|(s, _)| s)
            .collect();
        if source.is_none() {
            source = group_skills
                .iter()
                .find(|s| s.skill.name == "Arcanist Brand")
                .cloned();
        }
        if skill.group().is_some_and(|sg| std::ptr::eq(sg, group)) {
            collect_brand_triggered(env, group_skills, &mut triggered);
        }
    }
    Some((source?, triggered))
}

fn brand_effective_rate(
    env: &Env<'_>,
    source_db: &ModDB<'_>,
    source_cfg: &EvalConfig,
) -> Option<(f64, f64)> {
    let repeat_freq = skill_data_num(source_db, source_cfg, "repeatFrequency")?;
    if repeat_freq <= 0.0 {
        return None;
    }
    let act_inc = (100.0
        + source_db.sum(
            ModType::Inc,
            &["Speed", "BrandActivationFrequency"],
            source_cfg,
        ))
        / 100.0;
    let act_more = source_db.more(&["BrandActivationFrequency"], source_cfg);
    let attach_limit = source_db
        .sum(ModType::Base, &["BrandsAttachedLimit"], source_cfg)
        .min(source_db.sum(ModType::Base, &["ActiveBrandLimit"], source_cfg));
    let configured = env
        .config
        .input_number("BrandsAttachedToEnemy")
        .unwrap_or(0.0);
    let attached = if configured > 0.0 {
        configured.min(attach_limit)
    } else {
        attach_limit
    };
    let effective_rate = repeat_freq * act_inc * act_more * attached;
    let trigger_cd_adj = repeat_freq / act_more / act_inc;
    Some((effective_rate, trigger_cd_adj))
}

fn brand_rotation_cooldowns(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    skill_cd: f64,
    triggered: &[MainSkill<'_>],
) -> (Vec<f64>, usize) {
    if triggered.is_empty() {
        return (vec![skill_cd], 0);
    }
    let mut cooldowns = Vec::with_capacity(triggered.len());
    let mut target_index = 0usize;
    for (i, cand) in triggered.iter().enumerate() {
        if cand.skill.id == skill.skill.id {
            target_index = i;
        }
        let cand_db = cand.mod_db(env);
        let cand_cfg = cand.config();
        cooldowns.push(raw_cooldown(cand, &cand_db, &cand_cfg).unwrap_or(0.0));
    }
    (cooldowns, target_index)
}

/// Arcanist Brand trigger calculation (`CalcTriggers.lua:1349-1369, 585-605, 828-833, 898-899`).
fn arcanist_brand_trigger(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> Option<f64> {
    if skill.skill.name == "Arcanist Brand" {
        return None;
    }
    let (source, triggered) = arcanist_brand_group(env, skill)?;
    let source_db = source.mod_db(env);
    let source_cfg = source.config();
    let (effective_rate, trigger_cd_adj) = brand_effective_rate(env, &source_db, &source_cfg)?;

    let skill_cd = raw_cooldown(skill, db, cfg).unwrap_or(0.0);
    let skill_cd_rounded = if skill_cd > 0.0 {
        tick_round(skill_cd)
    } else {
        0.0
    };
    let action_cd = trigger_cd_adj.max(skill_cd_rounded);
    if action_cd > 0.0 {
        out.set("TriggerRateCap", 1.0 / action_cd);
    }
    out.set("EffectiveSourceRate", effective_rate);

    let (cooldowns, target_index) = brand_rotation_cooldowns(env, skill, skill_cd, &triggered);
    let mut rate = calc_multi_spell_rotation(&cooldowns, target_index, effective_rate, 100.0);
    if env.db.flag(&["HaveTriggerBots"], &EvalConfig::default()) && skill.has_type("Spell") {
        rate *= 2.0;
    }
    out.set("SkillTriggerRate", rate);
    out.set("Speed", rate);
    if rate > 0.0 {
        out.set("Time", 1.0 / rate);
    }
    add_trigger_damage_mods(db, &source_cfg);
    Some(rate)
}

/// True when another trigger, a totem, or a disabled skill uses the skill, so it cannot trigger
/// Manaforged Arrows (`isTriggered`, `CalcTriggers.lua:41-43, 97, 425`).
fn is_excluded_source(cand: &MainSkill<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> bool {
    !cand.enabled
        || cand.trigger_support().is_some()
        || cand.has_type("Triggered")
        || cand.has_type("InbuiltTrigger")
        || skill_data_flag(db, cfg, "triggered")
        || skill_data_flag(db, cfg, "triggeredByManaforged")
        || skill_data_flag(db, cfg, "triggeredByUnique")
        || cand.has_type("SummonsTotem")
        || cand.has_type("OtherThingUsesSkill")
}

/// Returns the `(hit_rate, mana_cost_raw)` of a bow attack that can trigger Manaforged Arrows.
fn manaforged_source_rate(
    env: &Env<'_>,
    cand: &MainSkill<'_>,
    pools: &Poe1CalcOutput,
) -> Option<(f64, f64)> {
    let cand_cfg = cand.config();
    if !cand.has_type("Attack") || !cand_cfg.flags.contains(ModFlags::BOW) {
        return None;
    }
    let mut cand_db = cand.mod_db(env);
    if is_excluded_source(cand, &cand_db, &cand_cfg) {
        return None;
    }
    let mut scratch = Poe1CalcOutput::default();
    super::super::seed_offence_pools(&mut scratch, pools);
    let action_speed = pools.stat("ActionSpeedMod").max(f64::EPSILON);
    let cand_timing = super::calculate(env, cand, &mut cand_db, &cand_cfg, &mut scratch);
    let (cand_speed, _, _) = super::super::speed(
        &cand_db,
        cand,
        env,
        &cand_cfg,
        action_speed,
        None,
        &cand_timing,
    );
    let hit_rate = super::hit_time_override(cand, &cand_db, &cand_cfg)
        .map_or(cand_speed, |over| 1.0 / over.hit_time);
    costs::calculate(cand, &cand_db, &cand_cfg, &mut scratch);
    Some((hit_rate, scratch.stat("ManaCostRaw")))
}

/// Finds the fastest non-Manaforged bow attack skill and returns its `(hit_rate, mana_cost_raw)`
/// (`CalcTriggers.lua:1406-1410`).
fn best_manaforged_source(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    pools: &Poe1CalcOutput,
) -> Option<(f64, f64)> {
    let set = gems::active_skill_set(env.doc)?;
    let use_second = gems::use_second_weapon_set(env.doc);
    let is_self = |cand: &MainSkill<'_>| {
        cand.skill.id == skill.skill.id
            && cand
                .group()
                .is_some_and(|cg| skill.group().is_some_and(|sg| std::ptr::eq(cg, sg)))
    };
    set.groups
        .iter()
        .filter(|g| g.enabled && gems::slot_in_active_set(g.slot.as_deref(), use_second))
        .flat_map(|group| MainSkill::resolve_group_all(env, group))
        .filter(|(cand, _)| !is_self(cand))
        .filter_map(|(cand, _)| manaforged_source_rate(env, &cand, pools))
        .fold(None, |best: Option<(f64, f64)>, cand| {
            if best.is_none_or(|(best_speed, _)| cand.0 > best_speed) {
                Some(cand)
            } else {
                best
            }
        })
}

/// Manaforged Arrows trigger calculation (`CalcTriggers.lua:541-605, 828, 1406-1410`).
fn manaforged_arrows_trigger(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    support: &GemEffect<'_>,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> Option<f64> {
    let (source_speed, source_cost) = best_manaforged_source(env, skill, out)?;
    let triggered_cost = out.stat("ManaCostRaw");
    let threshold = skill_data_num(db, cfg, "ManaForgedArrowsPercentThreshold")?;
    let effective_rate = if triggered_cost > 0.0 {
        if source_cost > 0.0 {
            source_speed / (triggered_cost * threshold / source_cost).ceil()
        } else {
            0.0
        }
    } else {
        source_speed
    };

    let icdr = modifier(db, cfg, &["CooldownRecovery"]).max(f64::EPSILON);
    let trigger_cd = support.level_def().and_then(|l| l.cooldown).unwrap_or(0.0);
    let triggered_cd =
        own_cooldown(skill, db, cfg) + db.sum(ModType::Base, &["CooldownRecovery"], cfg);
    let overridden = db
        .override_val(&["CooldownRecovery"], cfg)
        .and_then(|v| v.as_number());
    // The rotation never goes below the trigger cooldown (`CalcTriggers.lua:115`).
    let action_cd = overridden
        .unwrap_or(triggered_cd / icdr)
        .max(trigger_cd / icdr);
    let cap_cd = overridden.map_or_else(
        || tick_round(trigger_cd / icdr).max(tick_round(triggered_cd / icdr)),
        tick_round,
    );
    if cap_cd > 0.0 {
        out.set("TriggerRateCap", 1.0 / cap_cd);
    }
    out.set("EffectiveSourceRate", effective_rate);

    let rate = calc_multi_spell_rotation(&[action_cd], 0, effective_rate, 100.0);
    out.set("SkillTriggerRate", rate);
    out.set("Speed", rate);
    if rate > 0.0 {
        out.set("Time", 1.0 / rate);
    }
    add_trigger_damage_mods(db, cfg);
    Some(rate)
}
