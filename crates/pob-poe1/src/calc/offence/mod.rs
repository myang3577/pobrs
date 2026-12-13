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

pub(super) use self::ailments::dot_cfg_for;
use self::ailments::{AilmentSummary, Hand, HandAilments};
pub(in crate::calc) use self::costs::list_unpayable_skills;
pub(super) use self::dot::DOT_DPS_CAP;
use self::hit::breakdown::{SkillStage, capture_skill};
use self::hit::hands::{self, Passes};
use self::hit::hit_pass::SERVER_TICK_RATE;
pub(super) use self::hit::pvp::scaled_damage as pvp_scaled_damage;
use self::hit::weapons;
use self::skill::minions::Minion;
use self::skill::player::Player;
use self::skill::{MainSkill, SkillActor};
use self::skill_misc::skill_state::{self, CalculatedSkill};
pub(in crate::calc) use self::skill_misc::{count_brands, totems_summoned};
use self::timing::Timing;
pub(in crate::calc) use self::timing::warcry::exert_mods;
use super::breakdown::calcs::offence::hands as weapon_breakdowns;
use super::output::Poe1CalcOutput;
use super::setup::Env;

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
fn record_gem(env: &Env<'_>, skill: &MainSkill<'_>, out: &mut Poe1CalcOutput) {
    if skill.actor == SkillActor::Player && !skill.is_default_attack {
        let (level, quality) = skill.gem_level_and_quality();
        out.set_flag("GemHasLevel", true);
        out.set("GemLevel", f64::from(level));
        out.set_flag("GemHasQuality", true);
        // The modifiers of a disabled skill, which include its quality, do not apply.
        let quality = if skill.enabled() { quality } else { 0 };
        out.set("GemQuality", f64::from(quality));
        if let Some(breakdowns) = out.breakdown() {
            skill.record_gem_sources(env, breakdowns, (level, quality));
        }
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
        // Upstream records the gem of the main skill after its calculation
        // (`CalcPerform.lua:4050`), not of the skill that the mirage uses.
        record_gem(env, skill, out);
        return dps.unwrap_or_default();
    }
    record_gem(env, skill, out);
    if skill.enabled() {
        calculate_enabled_skill(env, player, skill, usage, out, details)
    } else {
        let db = skill.mod_db_with_parent(env, player.db);
        out.skill = skill_state::disabled(skill, &db);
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
    share_flask_stats(env, &mut db);
    let mut cfg = skill.config();
    cfg.distance = skill.skill_distance(env);
    let mut mods = usage.extra_mods.to_vec();
    if only_mirages {
        let used = (player, skill);
        mods.extend(skill_misc::mirage::exclusive_mods(
            env, used, &db, &cfg, out,
        ));
    }
    mods.extend(skill::transfers::mods(env, skill, &db, &cfg, out));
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
        share_flask_stats(env, &mut off_db);
        off_db.add_list(&mods);
        off_db
    });
    let off_hand = off_hand.as_ref().zip(off_base_db.as_ref());
    let mut passes = hands::run(env, (skill, &mut db, &cfg), off_hand, out, &mut capture);
    let primary = (skill, &db, &cfg);
    let total_dps = finish_hits(env, primary, &passes, out);
    hit::pvp::apply(env, primary, &mut passes, out);
    weapons::record_hits(skill, passes.hands.is_some(), out);
    if let Some(queries) = queries {
        let off_hand = passes.hands.as_ref().map(|(_, off)| off);
        hit::mod_queries::run(queries, env, (&db, &cfg), off_hand);
    }
    let single_pass = passes.hands.is_none().then(|| passes.branch_stats.clone());
    let summary = finish_skill_ailments(env, primary, mirage.as_ref(), passes, out, breakdown);
    skill_misc::self_hit::calculate(skill, &db, out);
    weapons::keep_for_weapons(skill, single_pass.as_ref(), out);
    (total_dps, summary, mirage)
}

/// Gives the skill the life flask stats, which its modifiers can read, before its hits
/// (`CalcOffence.lua:569-570`).
fn share_flask_stats(env: &Env<'_>, db: &mut ModDB<'_>) {
    for key in ["LifeFlaskRecovery", "LifeFlaskCharges"] {
        if let Some(&value) = env.db.state.multipliers.get(key) {
            db.state.set_stat(key, value);
        }
    }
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
    out.trigger_name = trigger.name;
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
    let both_weapons = passes.hands.is_some();
    let mut hands = vec![leech::Hand {
        skill,
        db,
        cfg,
        hit: passes.hands.as_ref().map(|(main, _)| main),
        table: skill.is_attack().then(|| {
            if both_weapons {
                "MainHand"
            } else {
                weapons::single_weapon(skill)
            }
        }),
    }];
    hands.extend(passes.hands.as_ref().map(|(_, off)| leech::Hand {
        skill: off.skill,
        db: &off.db,
        cfg: &off.cfg,
        hit: Some(&off.out),
        table: Some("OffHand"),
    }));
    leech::calculate(env, &hands, passes.double_hits, out);
    // Upstream sets `AverageBurstDamage` inside each hit pass, so dual-wielding keeps the last
    // pass's `AverageDamage` (`CalcOffence.lua:3846-3849`).
    let last = passes.hands.as_ref().map(|(_, off)| &off.out);
    let last = last.unwrap_or(out);
    let last = ["AverageDamage", "AverageHit", "HitChance"].map(|name| last.stat(name));
    skill_misc::calculate(env, skill, db, cfg, last.into(), out);
    total_dps
}

fn finish_skill_ailments(
    env: &Env<'_>,
    (skill, db, cfg): SkillStore<'_, '_>,
    mirage: Option<&skill_misc::mirage::MirageSummary>,
    passes: Passes<'_, '_>,
    out: &mut Poe1CalcOutput,
    mut breakdown: Option<&mut StatBreakdown>,
) -> AilmentSummary {
    let total_dps = out.stat("TotalDPS");
    let both_weapons = passes.hands.is_some();
    let mut hand = Hand {
        skill,
        db,
        cfg: cfg.clone(),
    };
    let inflicted = run_ailments(env, &mut hand, passes, out, breakdown.as_deref_mut());
    let mut summary = ailments::finish(env, &hand, inflicted, out);
    let show_avg = dot::show_average(skill, db, cfg, out);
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
        both_weapons,
    };
    out.skill = calculated.state(out);
    if let Some(mirage) = mirage {
        out.skill.set_flag(mirage.flag, true);
    }
    summary
}

/// Runs the ailment passes of a skill, with one pass for each weapon of a dual wielded attack.
fn run_ailments(
    env: &Env<'_>,
    main: &mut Hand<'_, '_>,
    passes: Passes<'_, '_>,
    out: &mut Poe1CalcOutput,
    mut breakdown: Option<&mut StatBreakdown>,
) -> HandAilments {
    let table = ailments::conversion(main);
    let enemy = hit::ailment_effects::EnemyAilments::read(out);
    let hits = (timing::hit_rate(out), &table, out.stat("CritChance"), enemy);
    let main_branch = passes.branch_stats;
    let Some((mut main_out, mut off)) = passes.hands else {
        let prefix = main
            .skill
            .is_attack()
            .then(|| weapon_breakdowns::prefix(main.skill.is_off_hand()));
        return weapon_breakdowns::weapon_pass(out, prefix, |out| {
            ailments::run_hand(env, main, hits, out, breakdown)
        });
    };
    hit::misc::calculate(env, main.skill, main.db, &main.cfg, &mut main_out);
    let main_ailments =
        ailments::run_hand(env, main, hits, &mut main_out, breakdown.as_deref_mut());
    let mut off_hand = Hand {
        skill: off.skill,
        db: &off.db,
        cfg: off.cfg,
    };
    // Both hands share the conditions that an ailment sets.
    for condition in ["SingleBleed", "NonPoisonedOnly"] {
        if let Some(active) = main.cfg.conditions.get(condition) {
            off_hand
                .cfg
                .conditions
                .insert(condition.to_owned(), *active);
        }
    }
    hit::misc::calculate(env, off.skill, &off.db, &off_hand.cfg, &mut off.out);
    let breakdown = breakdown.filter(|b| b.components.is_empty());
    let off_ailments = ailments::run_hand(env, &mut off_hand, hits, &mut off.out, breakdown);
    weapon_breakdowns::add_weapon(out, &mut main_out, false);
    weapon_breakdowns::add_weapon(out, &mut off.out, true);
    weapons::record("MainHand", &main_out, &main_branch, out);
    weapons::record("OffHand", &off.out, &off.branch_stats, out);
    let show_average = dot::show_average(main.skill, main.db, &main.cfg, out);
    let ignites_stack = main.db.flag(&["IgniteCanStack"], &main.cfg);
    dot::combine_hands(
        (&main_out, main_ailments),
        (&off.out, off_ailments),
        passes.double_hits,
        (show_average, ignites_stack),
        out,
    )
}

pub(super) fn breakdown(
    env: &mut Env<'_>,
    out: &mut Poe1CalcOutput,
    breakdown: &mut StatBreakdown,
) {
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

/// Whether the player itself uses the selected skill.
pub(super) fn main_skill_is_self_cast(env: &Env<'_>) -> bool {
    MainSkill::resolve(env)
        .is_some_and(|main| !main.is_ground_skill() && !main.has_type("Triggered"))
}

/// The query of the selected skill.
pub(super) fn main_skill_config(env: &Env<'_>) -> EvalConfig {
    MainSkill::resolve(env).map_or_default(|main| main.config())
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
pub(super) fn calculate(env: &mut Env<'_>, out: &mut Poe1CalcOutput, queries: &mut ModQueries<'_>) {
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
            if out.breakdowns.is_some() {
                minion.record_breakdowns();
            }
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
