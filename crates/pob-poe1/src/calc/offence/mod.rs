//! Core offence of the main skill: speed, accuracy, critical strikes, and hit damage
//! (`CalcOffence`). Linked support gems apply through the `SkillStatMap`. Damage over time,
//! ailments, and minions are not calculated. Dual wielding combines a main hand pass and an
//! off hand pass.

mod ailments;
mod conversion;
mod costs;
mod crit;
mod cull;
mod damage;
mod dot;
mod hit;
mod leech;
mod mitigation;
pub(super) mod skill;
mod skill_funcs;
mod skill_misc;
mod timing;

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

use self::ailments::AilmentSummary;
pub(super) use self::ailments::dot_cfg_for;
pub(super) use self::dot::DOT_DPS_CAP;
use self::hit::breakdown::{SkillStage, capture_skill};
use self::hit::hit_pass::{SERVER_TICK_RATE, hit_pass, speed};
use self::skill::minions::Minion;
use self::skill::{MainSkill, SkillActor};
pub(in crate::calc) use self::skill_misc::{active_brands, totems_summoned};
use super::modlib;
use super::output::Poe1CalcOutput;
use super::setup::Env;

/// Combines the off hand pass into the main hand stats (`combineStat` in `CalcOffence`): hit and
/// critical stats average, speed is the harmonic mean, and damage alternates between the hands
/// unless the skill hits with both at once.
fn combine_hands(
    out: &mut Poe1CalcOutput,
    off: &Poe1CalcOutput,
    double_hits: bool,
    off_hand_speed: bool,
) {
    for stat in [
        "AccuracyHitChance",
        "HitChance",
        "PreEffectiveCritChance",
        "CritChance",
        "CritMultiplier",
    ] {
        out.set(stat, f64::midpoint(out.stat(stat), off.stat(stat)));
    }
    let (main_speed, off_speed) = (out.stat("Speed"), off.stat("Speed"));
    let speed = if off_hand_speed {
        off_speed
    } else if main_speed == 0.0 || off_speed == 0.0 {
        0.0
    } else {
        2.0 / (1.0 / main_speed + 1.0 / off_speed)
    };
    out.set("Speed", speed);
    out.set("Time", if speed == 0.0 { 0.0 } else { 1.0 / speed });
    let total = out.stat("AverageDamage") + off.stat("AverageDamage");
    let average = if double_hits { total } else { total / 2.0 };
    out.set("AverageDamage", average);
    out.set("TotalDPS", average * speed);
    let impale_total = out.stat("impaleStoredHitAvg") + off.stat("impaleStoredHitAvg");
    out.set(
        "impaleStoredHitAvg",
        if double_hits {
            impale_total
        } else {
            impale_total / 2.0
        },
    );
}

/// Secondary stats that upstream `combineStat` sets for a skill that hits with both weapons.
/// Stats that neither hand produced (for example `ChillDuration` of a physical skill) end up `0`.
const COMBINED_SECONDARY_STATS: &[&str] = &[
    "PvpAverageDamage",
    "PvpTotalDPS",
    "BleedChance",
    "PoisonChance",
    "TotalPoisonDPS",
    "TotalPoisonStacks",
    "IgniteChance",
    "ChillEffectMod",
    "ChillDuration",
    "ShockChance",
    "ShockDuration",
    "ShockEffectMod",
    "FreezeChance",
    "FreezeDurationMod",
    "ScorchChance",
    "ScorchEffectMod",
    "ScorchDuration",
    "BrittleChance",
    "BrittleEffectMod",
    "BrittleDuration",
    "SapChance",
    "SapEffectMod",
    "SapDuration",
    "ImpaleChance",
    "ImpaleStoredDamage",
];

fn zero_unset_combined_stats(out: &mut Poe1CalcOutput, show_average: bool) {
    for stat in COMBINED_SECONDARY_STATS {
        // Upstream combines `TotalPoisonAverageDamage` instead of `TotalPoisonStacks` here.
        if show_average && *stat == "TotalPoisonStacks" {
            continue;
        }
        if !out.stats.contains_key(*stat) {
            out.set(stat, 0.0);
        }
    }
}

fn seed_offence_pools(dst: &mut Poe1CalcOutput, src: &Poe1CalcOutput) {
    for key in [
        "ActionSpeedMod",
        "Life",
        "LifeUnreserved",
        "Mana",
        "ManaUnreserved",
        "EnergyShield",
        "ChaosResist",
        "TotemChaosResist",
    ] {
        dst.set(key, src.stat(key));
    }
}

/// Runs the off-hand hit pass of a dual-wielded attack on its own output.
fn off_hand_hit_pass<'a>(
    env: &'a Env<'_>,
    off_skill: &MainSkill<'_>,
    off_base: &'a ModDB<'a>,
    main_db: &ModDB<'_>,
    out: &Poe1CalcOutput,
    capture: &mut impl FnMut(SkillStage<'_>, &MainSkill<'_>, &ModDB<'_>, &EvalConfig),
) -> (Poe1CalcOutput, ModDB<'a>, EvalConfig) {
    let mut off = Poe1CalcOutput::default();
    // Both hands share the player output upstream (`ModStore:GetStat`), so the off hand needs
    // the pools that the cost checks read.
    seed_offence_pools(&mut off, out);
    let mut off_db = ModDB::with_parent(off_base);
    off_db
        .state
        .actors
        .insert("enemy".to_owned(), &env.enemy_db);
    if main_db
        .state
        .conditions
        .get("CritInPast8Sec")
        .copied()
        .unwrap_or(false)
    {
        off_db.state.set_condition("CritInPast8Sec", true);
    }
    let mut off_cfg = off_skill.config();
    off_cfg.distance = Some(off_skill.skill_distance(env));
    hit_pass(env, off_skill, &mut off_db, &off_cfg, &mut off, capture);
    (off, off_db, off_cfg)
}

fn calculate_skill(
    env: &Env<'_>,
    player_db: &dyn ModStore,
    skill: &MainSkill<'_>,
    out: &mut Poe1CalcOutput,
) -> (
    f64,
    AilmentSummary,
    Option<skill_misc::mirage::MirageSummary>,
) {
    calculate_skill_with_mods(env, player_db, skill, &[], false, out)
}

/// The store that offence adds dynamic modifiers to. Minion skills keep one store, since
/// upstream only rebuilds the player's skill store (`CalcPerform.lua:1320`).
fn offence_db<'b>(
    skill: &MainSkill<'_>,
    base_db: &'b ModDB<'b>,
    player_db: &'b dyn ModStore,
) -> ModDB<'b> {
    if skill.actor == SkillActor::Minion {
        let mut single = ModDB::with_parent(player_db);
        single.add_db(base_db);
        single
            .state
            .multipliers
            .clone_from(&base_db.state.multipliers);
        single
            .state
            .conditions
            .clone_from(&base_db.state.conditions);
        single
    } else {
        ModDB::with_parent(base_db)
    }
}

fn calculate_skill_with_mods(
    env: &Env<'_>,
    player_db: &dyn ModStore,
    skill: &MainSkill<'_>,
    extra_mods: &[Mod],
    is_mirage: bool,
    out: &mut Poe1CalcOutput,
) -> (
    f64,
    AilmentSummary,
    Option<skill_misc::mirage::MirageSummary>,
) {
    calculate_skill_with(env, player_db, skill, extra_mods, is_mirage, out, None)
}

/// Minions that the calculated player skill summons per second (`skillData.summonSpeed`).
fn summon_rate(out: &Poe1CalcOutput) -> f64 {
    timing::hit_rate(out) * out.stat("SummonedMinionsPerCast")
}

fn record_gem(skill: &MainSkill<'_>, out: &mut Poe1CalcOutput) {
    if !skill.is_default_attack {
        let (level, quality) = skill.gem_level_and_quality();
        out.set_flag("GemHasLevel", true);
        out.set("GemLevel", f64::from(level));
        out.set_flag("GemHasQuality", true);
        // The modifiers of a disabled skill, which include its quality, do not apply.
        let quality = if skill.enabled { quality } else { 0 };
        out.set("GemQuality", f64::from(quality));
    }
}

fn calculate_skill_with(
    env: &Env<'_>,
    player_db: &dyn ModStore,
    skill: &MainSkill<'_>,
    extra_mods: &[Mod],
    is_mirage: bool,
    out: &mut Poe1CalcOutput,
    mut breakdown: Option<&mut pob_core::breakdown::StatBreakdown>,
) -> (
    f64,
    AilmentSummary,
    Option<skill_misc::mirage::MirageSummary>,
) {
    record_gem(skill, out);
    if !skill.enabled {
        return (0.0, AilmentSummary::default(), None);
    }
    // Mirror upstream `skillModList = new("ModList", baseSkillModList)` (`CalcPerform.lua:1320`)
    // so dynamic offence `MORE` modifiers (such as repeat bonuses) round separately from base
    // gem/support `MORE` modifiers.
    let mut base_db = skill.mod_db_with_parent(env, player_db);
    if is_mirage {
        base_db.state.set_condition("usedByMirage", true);
    }
    let mut db = offence_db(skill, &base_db, player_db);
    for m in extra_mods {
        db.add_mod(m.clone());
    }
    db.state.actors.insert("enemy".to_owned(), &env.enemy_db);
    let mut cfg = skill.config();
    cfg.distance = Some(skill.skill_distance(env));
    let mirage = if is_mirage {
        None
    } else {
        skill_misc::mirage::calculate(env, player_db, skill, &db, &cfg, out)
    };
    // Upstream copies the keystone state for attacks only (`CalcOffence.lua:2029`).
    if skill.is_attack() && env.keystones.iter().any(|name| name == "Precise Technique") {
        out.set_flag("PreciseTechnique", true);
    }
    let mut capture =
        |stage: SkillStage<'_>, skill: &MainSkill<'_>, db: &ModDB<'_>, cfg: &EvalConfig| {
            if let Some(b) = breakdown.as_deref_mut() {
                capture_skill(b, stage, env, skill, db, cfg);
            }
        };
    let timing = hit_pass(env, skill, &mut db, &cfg, out, &mut capture);
    let off_hand = skill.off_hand_pass(env);
    let off_base_db = off_hand
        .as_ref()
        .map(|s| s.mod_db_with_parent(env, player_db));
    let mut main_hit = None;
    let mut off_pass = None;
    let double_hits = modlib::skill_data_flag(&db, &cfg, "doubleHitsWhenDualWielding");
    if let (Some(off_skill), Some(off_base)) = (&off_hand, &off_base_db) {
        main_hit = Some(out.clone());
        let (off, off_db, off_cfg) =
            off_hand_hit_pass(env, off_skill, off_base, &db, out, &mut capture);
        combine_hands(
            out,
            &off,
            double_hits,
            db.flag(&["UseOffhandAttackSpeed"], &cfg),
        );
        off_pass = Some((off, off_db, off_cfg));
    }
    costs::per_second(skill, &db, &cfg, timing.repeats, timing.cooldown, out);
    let total_dps = out.stat("TotalDPS");
    hit::misc::calculate(env, skill, &db, &cfg, out);
    let mut hands = vec![leech::Hand {
        skill,
        db: &db,
        cfg: &cfg,
        hit: main_hit.as_ref(),
    }];
    if let (Some(off_skill), Some((off, off_db, off_cfg))) = (&off_hand, &off_pass) {
        hands.push(leech::Hand {
            skill: off_skill,
            db: off_db,
            cfg: off_cfg,
            hit: Some(off),
        });
    }
    leech::calculate(env, &hands, double_hits, out);
    // Upstream sets `AverageBurstDamage` inside each hit pass, so dual-wielding keeps the last
    // pass's `AverageDamage` (`CalcOffence.lua:3846-3849`).
    let last_average = off_pass.as_ref().map_or_else(
        || out.stat("AverageDamage"),
        |(off, _, _)| off.stat("AverageDamage"),
    );
    skill_misc::calculate(env, skill, &db, &cfg, last_average, out);
    let summary = finish_skill_ailments(
        env,
        &hands[0],
        mirage.as_ref(),
        (total_dps, off_hand.is_some()),
        out,
        breakdown,
    );
    (total_dps, summary, mirage)
}

fn finish_skill_ailments(
    env: &Env<'_>,
    primary: &leech::Hand<'_>,
    mirage: Option<&skill_misc::mirage::MirageSummary>,
    (total_dps, dual_wield): (f64, bool),
    out: &mut Poe1CalcOutput,
    mut breakdown: Option<&mut pob_core::breakdown::StatBreakdown>,
) -> AilmentSummary {
    let leech::Hand { skill, db, cfg, .. } = *primary;
    let mut summary = ailments::calculate(
        env,
        skill,
        db,
        cfg,
        !dual_wield,
        out,
        breakdown.as_deref_mut(),
    );
    let show_avg = dot::show_average(skill, db, cfg, out);
    if dual_wield {
        zero_unset_combined_stats(out, show_avg);
    }
    if let Some(b) = breakdown.as_deref_mut() {
        super::breakdown::offence::capture_skill_ailment(b, db, cfg, out);
    }
    let base_dps = if show_avg {
        out.stat("AverageDamage")
    } else {
        total_dps
    };
    let mirage_dps = mirage.map(|mirage_sum| {
        skill_misc::mirage::apply(
            mirage_sum,
            base_dps,
            &mut summary,
            show_avg,
            out,
            breakdown.as_deref_mut(),
        )
    });
    if let Some(b) = breakdown {
        if b.stat_key == "ImpaleDPS" {
            let rate = timing::hit_rate(out) * timing::dps_multiplier(db, cfg);
            b.add_components(&[(
                "Hits per second before accuracy",
                rate,
                pob_core::BreakdownUnit::PerSecond,
            )]);
        }
        if b.stat_key == "CombinedDPS" {
            let affected = mirage.map_or(summary.cull_multiplier, |m| {
                summary.cull_multiplier.max(m.summary.cull_multiplier)
            });
            let dot = if show_avg {
                0.0
            } else {
                out.stat("TotalDotDPS")
            };
            super::breakdown::offence::capture_combined(
                b,
                (base_dps, summary.impale_dps, dot, affected),
                mirage_dps,
            );
        }
    }
    summary
}

pub(super) fn breakdown(
    env: &Env<'_>,
    out: &mut Poe1CalcOutput,
    breakdown: &mut pob_core::breakdown::StatBreakdown,
) {
    out.set("CombinedDPS", 0.0);
    if breakdown.stat_key == "FullDPS" {
        skill_misc::full_dps::calculate(env, out);
    } else if let Some(skill) = MainSkill::resolve(env) {
        calculate_skill_with(env, &env.db, &skill, &[], false, out, Some(breakdown));
    }
    if breakdown.stat_key == "CombinedDPS" && breakdown.components.is_empty() {
        breakdown.add_components(&[("Skill DPS", 0.0, pob_core::BreakdownUnit::PerSecond)]);
    }
}

/// Returns true when the support gem with `support_id` supports the main skill
/// (`skillModList:Flag(nil, "SupportedBy...")`).
pub(super) fn main_skill_supported_by(env: &Env<'_>, support_id: &str) -> bool {
    MainSkill::resolve(env).is_some_and(|main| main.is_supported_by(support_id))
}

/// Whether the selected skill is used by a totem.
pub(super) fn main_skill_is_totem(env: &Env<'_>) -> bool {
    MainSkill::resolve(env).is_some_and(|main| main.has_flag("totem"))
}

/// Conditions that the main skill implies in combat, such as `AttackedRecently`.
pub(super) fn main_skill_conditions(env: &Env<'_>) -> Vec<&'static str> {
    MainSkill::resolve(env).map_or_default(|skill| skill_misc::recent_conditions(&skill))
}

/// `FortifyDuration` increase and override from the main skill's modifier store
/// (`CalcPerform.lua:681, 687`), falling back to `env.db` when there is no main skill.
pub(super) fn main_skill_fortify_duration(env: &Env<'_>) -> (f64, Option<f64>) {
    let cfg = EvalConfig::default();
    let read = |store: &dyn ModStore| {
        let inc = store.sum(ModType::Inc, &["FortifyDuration"], &cfg);
        let over = store
            .override_val(&["FortifyDuration"], &cfg)
            .and_then(|v| v.as_number());
        (inc, over)
    };
    MainSkill::resolve(env).map_or_else(|| read(&env.db), |main| read(&main.mod_db(env)))
}

/// Sets `Speed`, `Accuracy`, `HitChance`, `CritChance`, `CritMultiplier`, `AverageHit`,
/// `AverageDamage`, `TotalDPS`, ailments, `CombinedDPS`, and `FullDPS` for the main skill.
pub(super) fn calculate(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    // Upstream initialises these to zero, so a missing or disabled main skill keeps them.
    out.set("CombinedDPS", 0.0);
    out.set("FullDotDPS", 0.0);
    let main_skill = MainSkill::resolve(env);
    if let Some(ref skill) = main_skill {
        calculate_skill(env, &env.db, skill, out);
        if let Some(mut minion) = Minion::new(env, &env.db, skill) {
            minion.apply_buffs(env);
            minion.set_summon_rate(summon_rate(out));
            let limit = minion.limit;
            let (minion_out, _, _) = minion.calculate(true);
            out.add_minion(&minion_out);
            if let Some(limit) = limit {
                out.set("ActiveMinionLimit", limit);
            }
        }
    }
    // Upstream sets it inside the `activeSkillList` loop (`Calcs.lua:419-425`), which always
    // includes Default Attack even on gemless builds; only `true` is kept.
    let es_protects_mana = env
        .db
        .flag(&["EnergyShieldProtectsMana"], &EvalConfig::default());
    if es_protects_mana {
        out.set_flag("EnergyShieldProtectsMana", true);
    }
    if let Some(ref skill) = main_skill {
        costs::set_warnings(env, skill, es_protects_mana, out);
    }
    skill_misc::full_dps::calculate(env, out);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_average_leaves_total_poison_stacks_unset_for_dual_wield() {
        let mut shown = Poe1CalcOutput::default();
        zero_unset_combined_stats(&mut shown, true);
        assert!(!shown.stats.contains_key("TotalPoisonStacks"));
        assert!(shown.stats.contains_key("TotalPoisonDPS"));
        let mut hidden = Poe1CalcOutput::default();
        zero_unset_combined_stats(&mut hidden, false);
        assert_eq!(hidden.stat("TotalPoisonStacks"), 0.0);
    }
}
