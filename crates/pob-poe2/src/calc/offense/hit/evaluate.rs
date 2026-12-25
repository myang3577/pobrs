//! Evaluation of the selected skill and of skills included in full DPS.

use pob_core::breakdown::StatBreakdown;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModQueries, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;

use super::super::dot::{DotPassInputs, SkillSummary, calculate_ailments_and_dots};
use super::super::extra::{publish_projectiles, shows_max_hit};
use super::super::hands::{CombinedHandStats, HandResult, PassContext, build_hand_passes};
use super::super::mechanics::cost_level_def;
use super::super::skill_cfg::{is_fake_hit, is_weapon_attack};
use super::super::triggers::{self, SourceHits, TriggerEffect};
use super::super::{
    ShowAverage, apply_cast_speed_to_projectile_speed, apply_light_radius_conversions,
    apply_projectile_speed_to_damage, apply_seals, apply_spell_damage_to_attacks, average,
    build_enemy, costs, facebreaker_weapon, hands, is_dual_wield, is_trap_or_mine, outputs,
    prepare_skill_setup, replaced_unarmed_weapon, skill_cfg, skill_disable_reason, unarmed_weapon,
};
use super::cull::{Cull, cull_multiplier};
use super::{breakdown, leech, mod_queries, skill_state};
use crate::calc::breakdown::calcs;
use crate::calc::items::Weapon;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::{self, MainSkill, SkillSetup};

/// What the evaluation of a skill writes, and the trigger that it applies.
#[derive(Default)]
pub(in crate::calc::offense) struct SkillEvaluation<'a, 'q> {
    pub stats: Option<&'a mut CalcOutput>,
    pub breakdown: Option<(&'a BuildDocument, &'a mut StatBreakdown)>,
    pub trigger: Option<&'a TriggerEffect>,
    /// Queries of the modifiers of the skill.
    pub queries: Option<&'a mut ModQueries<'q>>,
}

fn double_hits_when_dual_wielding(setup: &SkillSetup) -> bool {
    setup
        .data
        .get("doubleHitsWhenDualWielding")
        .is_some_and(|value| *value != 0.0)
}

pub(in crate::calc::offense) fn evaluate_skill(
    env: &Env,
    main: &MainSkill<'_>,
    group_slot: Option<&str>,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    action_speed: f64,
    SkillEvaluation {
        stats: out,
        breakdown,
        trigger,
        queries,
    }: SkillEvaluation<'_, '_>,
) -> (SkillSummary, u32) {
    let unarmed = unarmed_weapon(env, constants);
    let main_weapon = env.gear.weapon.as_ref().unwrap_or(&unarmed);
    let (mut base_db, mut setup, level) =
        prepare_skill_setup(env, main, main_weapon, group_slot, data, constants);
    let replaced = setup
        .skill_flags
        .contains("replaceUnarmed")
        .then(|| setup.data.get("attackTime").copied())
        .flatten()
        .map(replaced_unarmed_weapon)
        .or_else(|| facebreaker_weapon(env, main.skill, &setup, main_weapon));
    let main_weapon = replaced.as_ref().unwrap_or(main_weapon);
    apply_offense_modifiers(
        env,
        main,
        (main_weapon, group_slot),
        data,
        &mut base_db,
        &mut setup,
    );
    if let Some(trigger) = trigger {
        trigger.apply(&mut base_db, &mut setup);
    }
    let level_def = skill::level_def(main.skill, level);
    let enemy = build_enemy(env, constants);

    let mh_cfg = skill_cfg(
        env,
        main.skill,
        &setup,
        Some(main_weapon),
        Some("MainHandAttack"),
        group_slot.map(str::to_owned),
    );
    skill::totems::publish_summoned(env, &setup, &mut base_db, &mh_cfg);
    let cost_def = cost_level_def(main, data, level);
    costs::publish_costs(&mut base_db, &mh_cfg, cost_def.map(|l| &l.cost));
    publish_projectiles(&mut base_db, &mh_cfg, &setup, env);
    let is_attack = is_weapon_attack(&mh_cfg);
    let shield_attack = is_attack && setup.skill_flags.contains("shieldAttack");
    let triggered_by_savior = triggers::triggered_by_savior(main.skill, &setup);
    let disable_reason = skill_disable_reason(main.skill, &setup, env);
    if let Some(reason) = disable_reason.filter(|_| main.minion.is_none()) {
        record_unusable_skill(main, (env, &mh_cfg, reason), out, breakdown);
        let summary = SkillSummary {
            triggered_by_savior,
            ..SkillSummary::default()
        };
        return (summary, level);
    }
    let dual_wield = !shield_attack && is_dual_wield(env, &setup, main_weapon, is_attack);
    if dual_wield && double_hits_when_dual_wielding(&setup) {
        base_db.add_mod(
            Mod::number("DPS", ModType::More, 100.0).with_source("Hits with both weapons"),
        );
    }

    let pass_ctx = PassContext {
        env,
        db: &base_db,
        main,
        setup: &setup,
        level_def,
        cost_def,
        group_slot,
        enemy: &enemy,
        action_speed,
        tick_rate: env.misc.server_tick_rate,
        is_trap_or_mine: is_trap_or_mine(&setup),
        breakdowns: out.as_ref().is_some_and(|o| o.breakdowns.is_some()),
    };
    let mut summary = evaluate_passes(
        &pass_ctx,
        main_weapon,
        (is_attack, dual_wield, shield_attack),
        constants,
        SkillEvaluation {
            stats: out,
            breakdown,
            trigger,
            queries,
        },
    );
    summary.triggered_by_savior = triggered_by_savior;
    (summary, level)
}

/// Applies bonuses that upstream adds only in the offense pass for the skill being evaluated.
fn apply_offense_modifiers(
    env: &Env,
    main: &MainSkill<'_>,
    (weapon, group_slot): (&Weapon, Option<&str>),
    data: &GameDataBundle,
    db: &mut ModDB<'_>,
    setup: &mut SkillSetup,
) {
    db.add_list(&skill::support_color_mods(main, data, db));
    apply_cast_speed_to_projectile_speed(db);
    apply_spell_damage_to_attacks(db);
    apply_projectile_speed_to_damage(db);
    let cfg = skill_cfg(
        env,
        main.skill,
        setup,
        Some(weapon),
        None,
        group_slot.map(str::to_owned),
    );
    apply_light_radius_conversions(db, &cfg);
    if !env.is_minion {
        apply_seals(db, &cfg, main.skill.cast_time, &mut setup.data);
    }
}

/// Evaluates the hands of a skill, and then its Ailments and damage over time.
fn evaluate_passes(
    ctx: &PassContext<'_>,
    main_weapon: &Weapon,
    (is_attack, dual_wield, shield_attack): (bool, bool, bool),
    constants: &Poe2Constants,
    SkillEvaluation {
        stats: mut out,
        mut breakdown,
        trigger,
        queries,
    }: SkillEvaluation<'_, '_>,
) -> SkillSummary {
    let passes = build_hand_passes(ctx, main_weapon, is_attack, dual_wield, shield_attack);
    let average = average(ctx.main, ctx.setup, &passes[0]);
    let combines_hits = average.combines_hits;
    let reloads = passes[0].reload.is_some();
    let max_hit = shows_max_hit(ctx, &passes[0].cfg);
    let show_average = ShowAverage {
        hands: average.data.hands || max_hit,
        skill: average.data.skill || !reloads && max_hit,
    };
    if let Some((doc, breakdown)) = breakdown.as_mut() {
        breakdown::capture(
            breakdown,
            doc,
            ctx,
            &passes,
            main_weapon,
            (shield_attack, combines_hits),
        );
    }
    let comb = hands::combine_hand_passes(&passes, combines_hits, ctx.setup);
    let cull = skill_cull(ctx, &passes[0], &comb);
    let (cull_percent, cull_mult) = (cull.percent, cull.mult);
    if let Some(b) = out.as_deref_mut().and_then(CalcOutput::breakdown) {
        calcs::offense::average::culling_strike(b, &cull.parts);
    }

    // The totem placement speed sets the cost per second of totem skills.
    if let Some(o) = out
        .as_deref_mut()
        .filter(|_| ctx.setup.skill_flags.contains("totem"))
    {
        skill::totems::record(o, ctx.env, ctx.db, &passes[0].cfg, ctx.setup, constants);
    }

    if let Some(o) = out.as_deref_mut() {
        record_outputs(
            ctx,
            constants,
            &passes,
            &comb,
            (is_attack, combines_hits, show_average),
            (o, breakdown.as_mut().map(|(_, b)| &mut **b)),
        );
        if let Some(trigger) = trigger {
            trigger.record(o);
        }
        let hands = (is_attack, shield_attack, combines_hits);
        super::pvp::record(ctx, (&passes, &comb), hands, o);
        record_breakdowns(ctx, &passes, hands, o);
    }

    let dot_inputs = DotPassInputs {
        env: ctx.env,
        db: ctx.db,
        cfg: &passes[0].cfg,
        setup: ctx.setup,
        enemy: ctx.enemy,
        constants,
        passes: &passes,
        combines_hits,
        show_average: show_average.skill,
        average_damage: comb.average_damage,
        total_dps: comb.total_dps,
        hits: SourceHits::new(
            &passes,
            &comb,
            (combines_hits, double_hits_when_dual_wielding(ctx.setup)),
        ),
        cull_mult,
        cull_percent,
    };
    let summary =
        calculate_ailments_and_dots(&dot_inputs, out.as_deref_mut(), breakdown.map(|(_, b)| b));
    if let Some(out) = out {
        if dual_wield {
            record_dual_wield_outputs(out);
        }
        super::super::decay::record_skill(ctx, &passes[0].cfg, out);
        super::self_hit::record(ctx, out);
        let averages = (show_average.skill, average.flag || !reloads && max_hit);
        out.skill =
            skill_state::skill_state(ctx, &passes, (is_attack, shield_attack), averages, out);
    }
    if let Some(queries) = queries {
        mod_queries::run(queries, ctx, &passes);
    }
    summary
}

/// Writes the breakdowns of the skill, in a calculation of the Calcs tab.
fn record_breakdowns(
    ctx: &PassContext<'_>,
    passes: &[HandResult],
    (is_attack, shield_attack, combines_hits): (bool, bool, bool),
    o: &mut CalcOutput,
) {
    let Some(mut b) = o.breakdowns.take() else {
        return;
    };
    let pass_kind = match (is_attack, shield_attack) {
        (false, _) => calcs::offense::PassKind::Skill,
        (true, false) => calcs::offense::PassKind::Weapons,
        (true, true) => calcs::offense::PassKind::OffHand,
    };
    let kind = calcs::offense::SkillPasses {
        kind: pass_kind,
        combines_hits,
        double_hits: double_hits_when_dual_wielding(ctx.setup),
    };
    calcs::offense::skill(&mut b, ctx, passes, kind, o);
    o.breakdowns = Some(b);
}

fn record_dual_wield_outputs(out: &mut CalcOutput) {
    for stat in ["BleedChance", "PoisonChance", "IgniteChance"] {
        let hand = |prefix| out.number(&format!("{prefix}.{stat}")).unwrap_or(0.0);
        out.set(stat, hand("MainHand").midpoint(hand("OffHand")));
    }
    for stat in AVERAGED_HAND_STATS {
        if out.number(stat).is_none() {
            out.set(stat, 0.0);
        }
    }
}

/// Stats that are 0 when neither of two hands has them, because they are the average of both
/// (`combineStat` in `CalcOffence.lua`).
const AVERAGED_HAND_STATS: [&str; 12] = [
    "AccuracyHitChanceUncapped",
    "AftershockChance",
    "ChillDuration",
    "ChillEffectMod",
    "CritBifurcates",
    "FreezeChance",
    "ImpaleStoredDamage",
    "PvpAverageDamage",
    "PvpTotalDPS",
    "ShockChance",
    "ShockDuration",
    "ShockEffectMod",
];

/// Outputs of a skill that the equipment cannot use. Its gem has no level modifiers.
fn record_unusable_skill(
    main: &MainSkill<'_>,
    (env, cfg, reason): (&Env, &EvalConfig, &str),
    out: Option<&mut CalcOutput>,
    breakdown: Option<(&BuildDocument, &mut StatBreakdown)>,
) {
    if let Some(o) = out {
        o.skill = skill_state::disabled(&env.db, cfg);
        o.skill.disable_reason = Some(reason.to_owned());
        o.set("CombinedDPS", 0.0);
        if main.has_source() {
            o.set_flag("GemHasLevel", true);
            o.set("GemLevel", 1.0);
            o.set("GemQuality", 0.0);
            // The skill has no level modifiers, so the gem gives no level and no quality.
            if let Some(b) = o.breakdown() {
                let parts = calcs::defense::gem::GemLevel {
                    gem: 0.0,
                    support: 0.0,
                    items: 0.0,
                    corruption: 0.0,
                    inherits: false,
                    total: 1.0,
                };
                calcs::defense::gem::level(b, &parts);
                calcs::defense::gem::quality(b, [0.0; 3], 0.0);
            }
        }
    }
    if let Some((_, b)) = breakdown.filter(|(_, b)| b.stat_key == "CombinedDPS") {
        b.add_components(&[(
            "Skill DPS without usable equipment",
            0.0,
            pob_core::BreakdownUnit::PerSecond,
        )]);
    }
}

fn skill_cull(ctx: &PassContext<'_>, hand: &HandResult, comb: &CombinedHandStats) -> Cull {
    let hit_rate =
        comb.hit_chance / 100.0 * comb.hit_speed.unwrap_or(comb.speed) * comb.dps_multiplier;
    let mut cull = cull_multiplier(ctx.env, ctx.db, &hand.cfg, comb.crit_chance, hit_rate);
    // A skill without hits does not cull.
    if is_fake_hit(&hand.cfg) {
        cull.percent = 0.0;
        cull.mult = 1.0;
        cull.parts.total = 0.0;
    }
    cull
}

fn record_outputs(
    ctx: &PassContext<'_>,
    constants: &Poe2Constants,
    passes: &[HandResult],
    comb: &CombinedHandStats,
    (is_attack, combines_hits, show_average): (bool, bool, ShowAverage),
    (out, breakdown): (&mut CalcOutput, Option<&mut StatBreakdown>),
) {
    let input = outputs::SkillOutputs {
        env: ctx.env,
        db: ctx.db,
        main: ctx.main,
        setup: ctx.setup,
        enemy: ctx.enemy,
        constants,
        cost_def: ctx.cost_def,
        level_def: ctx.level_def,
        passes,
        comb,
        is_attack,
        combines_hits,
        show_average,
    };
    outputs::record(&input, out);
    if let Some(b) = breakdown {
        if b.stat_key == "AverageHit" {
            b.final_value = comb.average_hit;
        }
        leech::capture(b, &input.hit_stats(), out);
    }
}
