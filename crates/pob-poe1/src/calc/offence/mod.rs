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

use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModQueries, ModStore, ModType};

use self::ailments::AilmentSummary;
pub(super) use self::ailments::dot_cfg_for;
pub(in crate::calc) use self::costs::list_unpayable_skills;
pub(super) use self::dot::DOT_DPS_CAP;
use self::hit::breakdown::{SkillStage, capture_skill};
use self::hit::hands::{self, Passes};
use self::hit::hit_pass::SERVER_TICK_RATE;
use self::hit::weapon_stats;
use self::skill::minions::Minion;
use self::skill::player::Player;
use self::skill::{MainSkill, SkillActor};
use self::skill_misc::skill_state::{self, CalculatedSkill};
pub(in crate::calc) use self::skill_misc::{active_brands, totems_summoned};
use self::timing::Timing;
pub(in crate::calc) use self::timing::warcry::exert_mods;
use super::output::Poe1CalcOutput;
use super::setup::Env;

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

/// DPS of the hits of a skill, its ailments, and the mirages that use it.
type SkillResult = (
    f64,
    AilmentSummary,
    Option<skill_misc::mirage::MirageSummary>,
);

/// What the calculation of a skill gives besides its outputs.
#[derive(Default)]
struct SkillDetails<'d, 'q> {
    breakdown: Option<&'d mut StatBreakdown>,
    /// Queries of the modifiers of the skill.
    queries: Option<&'d mut ModQueries<'q>>,
}

/// How another calculation uses a skill.
#[derive(Clone, Copy, Default)]
struct SkillUse<'m> {
    extra_mods: &'m [Mod],
    /// A mirage uses the skill.
    mirage: bool,
    /// Number of triggered skills that wait for this one.
    waiting: u32,
}

fn calculate_skill(
    env: &Env<'_>,
    player: &Player<'_>,
    skill: &MainSkill<'_>,
    out: &mut Poe1CalcOutput,
) -> SkillResult {
    let details = SkillDetails::default();
    calculate_skill_with(env, player, skill, SkillUse::default(), out, details)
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

/// Minions that the calculated player skill summons per second (`skillData.summonSpeed`).
fn summon_rate(out: &Poe1CalcOutput) -> f64 {
    timing::hit_rate(out) * out.stat("SummonedMinionsPerCast")
}

/// Records the level and the quality of the gem of a skill of the player.
fn record_gem(skill: &MainSkill<'_>, out: &mut Poe1CalcOutput) {
    if skill.actor == SkillActor::Player && !skill.is_default_attack {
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
    player: &Player<'_>,
    skill: &MainSkill<'_>,
    usage: SkillUse<'_>,
    out: &mut Poe1CalcOutput,
    details: SkillDetails<'_, '_>,
) -> SkillResult {
    if !usage.mirage && skill_misc::mirage::is_mirage_skill(skill) {
        let dps = skill_misc::mirage::use_skill(env, player, skill, usage.waiting, out, details);
        return dps.unwrap_or_default();
    }
    record_gem(skill, out);
    if skill.enabled {
        calculate_enabled_skill(env, player, skill, usage, out, details)
    } else {
        out.skill = skill_state::disabled();
        SkillResult::default()
    }
}

fn calculate_enabled_skill(
    env: &Env<'_>,
    player: &Player<'_>,
    skill: &MainSkill<'_>,
    usage: SkillUse<'_>,
    out: &mut Poe1CalcOutput,
    SkillDetails {
        mut breakdown,
        queries,
    }: SkillDetails<'_, '_>,
) -> SkillResult {
    let only_mirages = !usage.mirage && skill_misc::mirage::is_only_used_by_mirages(skill);
    let used_by_mirage = only_mirages.then(|| skill.used_by_mirage());
    let skill = used_by_mirage.as_ref().unwrap_or(skill);
    // Mirror upstream `skillModList = new("ModList", baseSkillModList)` (`CalcPerform.lua:1320`)
    // so dynamic offence `MORE` modifiers (such as repeat bonuses) round separately from base
    // gem/support `MORE` modifiers.
    let mut base_db = skill.mod_db_with_parent(env, player.db);
    if usage.mirage || only_mirages {
        base_db.state.set_condition("usedByMirage", true);
    }
    let mut db = offence_db(skill, &base_db, player.db);
    db.state.actors.insert("enemy".to_owned(), &env.enemy_db);
    let mut cfg = skill.config();
    cfg.distance = skill.skill_distance(env);
    let mut mods = usage.extra_mods.to_vec();
    if only_mirages {
        let used = (player, skill);
        mods.extend(skill_misc::mirage::exclusive_mods(
            env, used, &db, &cfg, out,
        ));
    }
    mods.extend(skill_misc::wand_damage(env, skill, &db, &cfg));
    db.add_list(&mods);
    let mirage = if usage.mirage {
        None
    } else {
        skill_misc::mirage::calculate(env, player, skill, &db, &cfg, out)
    };
    let Some(trigger_mods) = trigger_mods((env, player), skill, (&db, &mut cfg), usage, out) else {
        return SkillResult::default();
    };
    db.add_list(&trigger_mods);
    mods.extend(trigger_mods);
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
    let off_hand = skill.off_hand_pass(env);
    let off_base_db = off_hand.as_ref().map(|s| {
        let mut off_db = s.mod_db_with_parent(env, player.db);
        off_db.add_list(&mods);
        off_db
    });
    let off_hand = off_hand.as_ref().zip(off_base_db.as_ref());
    let passes = hands::run(env, (skill, &mut db, &cfg), off_hand, out, &mut capture);
    let primary = (skill, &db, &cfg);
    let total_dps = finish_hits(env, primary, &passes, out);
    weapon_stats::record(skill, &passes, out);
    let summary = finish_skill_ailments(
        env,
        primary,
        mirage.as_ref(),
        (total_dps, passes.hands.is_some()),
        out,
        breakdown,
    );
    if let Some(queries) = queries {
        let off_hand = passes.hands.as_ref().map(|(_, off)| off);
        hit::mod_queries::run(queries, env, (&db, &cfg), off_hand);
    }
    (total_dps, summary, mirage)
}

/// Modifiers of a skill that something triggers. `None` for a skill that cannot be used.
fn trigger_mods<'e>(
    (env, player): (&'e Env<'_>, &'e Player<'_>),
    skill: &'e MainSkill<'_>,
    (db, cfg): (&'e ModDB<'e>, &mut EvalConfig),
    usage: SkillUse<'_>,
    out: &mut Poe1CalcOutput,
) -> Option<Vec<Mod>> {
    if usage.mirage || skill.actor == SkillActor::Minion {
        return Some(Vec::new());
    }
    let trigger = timing::triggers::TriggerContext {
        env,
        player,
        skill,
        db,
        cfg,
        waiting: usage.waiting,
    }
    .resolve(out);
    let Some(trigger) = trigger else {
        return Some(Vec::new());
    };
    cfg.conditions.insert("SkillIsTriggered".to_owned(), true);
    (!trigger.disabled).then_some(trigger.mods)
}

/// Modifiers of a skill, with its query context.
type SkillStore<'s, 'e> = (&'s MainSkill<'e>, &'s ModDB<'s>, &'s EvalConfig);

/// Sets the outputs that follow from the hit passes. Returns the DPS of the hits.
fn finish_hits(
    env: &Env<'_>,
    (skill, db, cfg): SkillStore<'_, '_>,
    passes: &Passes<'_, '_>,
    out: &mut Poe1CalcOutput,
) -> f64 {
    let Timing { repeats, cooldown } = passes.timing;
    costs::per_second(skill, db, cfg, repeats, cooldown, out);
    let total_dps = out.stat("TotalDPS");
    hit::misc::calculate(env, skill, db, cfg, out);
    let mut hands = vec![leech::Hand {
        skill,
        db,
        cfg,
        hit: passes.hands.as_ref().map(|(main, _)| main),
    }];
    hands.extend(passes.hands.as_ref().map(|(_, off)| leech::Hand {
        skill: off.skill,
        db: &off.db,
        cfg: &off.cfg,
        hit: Some(&off.out),
    }));
    leech::calculate(env, &hands, passes.double_hits, out);
    // Upstream sets `AverageBurstDamage` inside each hit pass, so dual-wielding keeps the last
    // pass's `AverageDamage` (`CalcOffence.lua:3846-3849`).
    let last = passes.hands.as_ref().map(|(_, off)| &off.out);
    let last_average = last.unwrap_or(out).stat("AverageDamage");
    skill_misc::calculate(env, skill, db, cfg, last_average, out);
    total_dps
}

fn finish_skill_ailments(
    env: &Env<'_>,
    (skill, db, cfg): SkillStore<'_, '_>,
    mirage: Option<&skill_misc::mirage::MirageSummary>,
    (total_dps, dual_wield): (f64, bool),
    out: &mut Poe1CalcOutput,
    mut breakdown: Option<&mut StatBreakdown>,
) -> AilmentSummary {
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
    let calculated = CalculatedSkill {
        env,
        skill,
        db,
        cfg,
        both_weapons: dual_wield,
    };
    out.skill = calculated.state(out);
    summary
}

pub(super) fn breakdown(env: &Env<'_>, out: &mut Poe1CalcOutput, breakdown: &mut StatBreakdown) {
    out.set("CombinedDPS", 0.0);
    if breakdown.stat_key == "FullDPS" {
        skill_misc::full_dps::calculate(env, out);
    } else if let Some(skill) = MainSkill::resolve(env) {
        calculate_skill_with(
            env,
            &Player::new(env, &env.db, out),
            &skill,
            SkillUse::default(),
            out,
            SkillDetails {
                breakdown: Some(breakdown),
                queries: None,
            },
        );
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
pub(super) fn calculate(env: &Env<'_>, out: &mut Poe1CalcOutput, queries: &mut ModQueries<'_>) {
    // Upstream initialises these to zero, so a missing or disabled main skill keeps them.
    out.set("CombinedDPS", 0.0);
    out.set("FullDotDPS", 0.0);
    let main_skill = MainSkill::resolve(env);
    out.skill_choices = main_skill.as_ref().and_then(|skill| skill.choices(env));
    if let Some(ref skill) = main_skill {
        let player = Player::new(env, &env.db, out);
        let minion = Minion::new(env, &env.db, skill);
        let (player_queries, minion_queries) = queries.split(minion.is_some());
        let details = SkillDetails {
            breakdown: None,
            queries: player_queries,
        };
        calculate_skill_with(env, &player, skill, SkillUse::default(), out, details);
        if let Some(mut minion) = minion {
            minion.apply_buffs(env);
            minion.set_summon_rate(summon_rate(out));
            let limit = minion.limit;
            let (minion_out, _, _) = minion.calculate(&player, true, minion_queries);
            out.add_minion(&minion_out);
            if let Some(limit) = limit {
                out.set("ActiveMinionLimit", limit);
            }
        }
    }
    queries.run_without_skill(&env.db, &env.enemy_db);
    // Upstream sets it inside the `activeSkillList` loop (`Calcs.lua:419-425`), which always
    // includes Default Attack even on gemless builds; only `true` is kept.
    let es_protects_mana = env
        .db
        .flag(&["EnergyShieldProtectsMana"], &EvalConfig::default());
    if es_protects_mana {
        out.set_flag("EnergyShieldProtectsMana", true);
    }
    if let Some(skill) = &main_skill {
        costs::set_warnings(env, skill, out);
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
