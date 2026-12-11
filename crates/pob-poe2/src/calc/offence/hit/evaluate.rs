//! Evaluation of the selected skill and of skills included in full DPS.

use pob_core::breakdown::StatBreakdown;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::ModFlags;
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;

use super::super::dot::{
    DotPassInputs, SkillSummary, calculate_ailments_and_dots, cull_multiplier,
};
use super::super::hands::{CombinedHandStats, HandResult, PassContext, build_hand_passes};
use super::super::{
    SERVER_TICK_RATE, average_flags, build_enemy, costs, hands, is_dual_wield, is_trap_or_mine,
    outputs, prepare_skill_setup, skill_cfg, unarmed_weapon,
};
use super::{breakdown, leech};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::{self, MainSkill};

#[derive(Default)]
pub(in crate::calc::offence) struct SkillEvaluationOutput<'a> {
    pub stats: Option<&'a mut CalcOutput>,
    pub breakdown: Option<(&'a BuildDocument, &'a mut StatBreakdown)>,
}

pub(in crate::calc::offence) fn evaluate_skill(
    env: &Env,
    main: &MainSkill<'_>,
    group_slot: Option<&str>,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    action_speed: f64,
    SkillEvaluationOutput {
        stats: mut out,
        mut breakdown,
    }: SkillEvaluationOutput<'_>,
) -> (SkillSummary, u32) {
    let unarmed = unarmed_weapon(env, constants);
    let main_weapon = env.gear.weapon.as_ref().unwrap_or(&unarmed);
    let (mut base_db, setup, level) =
        prepare_skill_setup(env, main, main_weapon, group_slot, data, constants);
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
    let is_totem = skill::totems::publish_summoned(env, &setup, &mut base_db, &mh_cfg);
    costs::publish_life_cost(&mut base_db, &mh_cfg, level_def.map(|l| &l.cost));
    let is_attack = mh_cfg.flags.contains(ModFlags::ATTACK);
    let shield_attack = is_attack && setup.skill_flags.contains("shieldAttack");
    let requires_shield = setup.types.contains("RequiresShield") || shield_attack;
    // Only skills that a minion uses are exempt (`activeSkill.summonSkill`), and `pobrs` only
    // calculates player skills.
    if requires_shield && !env.gear.has_shield {
        record_unusable_skill(out, breakdown);
        return (SkillSummary::default(), level);
    }
    let dual_wield = !shield_attack && is_dual_wield(env, &setup, main_weapon, is_attack);

    let pass_ctx = PassContext {
        env,
        db: &base_db,
        main,
        setup: &setup,
        level_def,
        group_slot,
        enemy: &enemy,
        action_speed,
        tick_rate: env.misc("ServerTickRate", SERVER_TICK_RATE),
        is_trap_or_mine: is_trap_or_mine(&setup),
    };
    let passes = build_hand_passes(&pass_ctx, main_weapon, is_attack, dual_wield, shield_attack);
    let (combines_hits, show_average) = average_flags(&setup, &passes[0]);
    if let Some((doc, breakdown)) = breakdown.as_mut() {
        breakdown::capture(
            breakdown,
            doc,
            &pass_ctx,
            &passes,
            main_weapon,
            (shield_attack, combines_hits),
        );
    }
    let comb = hands::combine_hand_passes(&passes, combines_hits, &setup);
    let (cull_percent, cull_mult) = skill_cull(&pass_ctx, &passes[0], &comb, constants);

    // The totem placement speed sets the cost per second of totem skills.
    if let Some(o) = out.as_deref_mut().filter(|_| is_totem) {
        skill::totems::record(o, env, &base_db, &passes[0].cfg, &setup, constants);
    }

    if let Some(o) = out.as_deref_mut() {
        record_outputs(
            &pass_ctx,
            constants,
            level,
            &passes,
            &comb,
            (is_attack, combines_hits, show_average),
            (o, breakdown.as_mut().map(|(_, b)| &mut **b)),
        );
    }

    let dot_inputs = DotPassInputs {
        env,
        db: &base_db,
        cfg: &passes[0].cfg,
        setup: &setup,
        enemy: &enemy,
        constants,
        passes: &passes,
        combines_hits,
        show_average,
        average_damage: comb.average_damage,
        total_dps: comb.total_dps,
        cull_mult,
        cull_percent,
    };
    (
        calculate_ailments_and_dots(&dot_inputs, out, breakdown.map(|(_, b)| b)),
        level,
    )
}

fn record_unusable_skill(
    out: Option<&mut CalcOutput>,
    breakdown: Option<(&BuildDocument, &mut StatBreakdown)>,
) {
    if let Some(o) = out {
        o.set("CombinedDPS", 0.0);
    }
    if let Some((_, b)) = breakdown.filter(|(_, b)| b.stat_key == "CombinedDPS") {
        b.add_components(&[(
            "Skill DPS without required shield",
            0.0,
            pob_core::BreakdownUnit::PerSecond,
        )]);
    }
}

fn skill_cull(
    ctx: &PassContext<'_>,
    hand: &HandResult,
    comb: &CombinedHandStats,
    constants: Option<&GameConstantsBundle>,
) -> (f64, f64) {
    let hit_rate =
        comb.hit_chance / 100.0 * comb.hit_speed.unwrap_or(comb.speed) * comb.dps_multiplier;
    cull_multiplier(
        ctx.env,
        ctx.db,
        &hand.cfg,
        comb.crit_chance,
        hit_rate,
        constants,
    )
}

fn record_outputs(
    ctx: &PassContext<'_>,
    constants: Option<&GameConstantsBundle>,
    level: u32,
    passes: &[HandResult],
    comb: &CombinedHandStats,
    (is_attack, combines_hits, show_average): (bool, bool, bool),
    (out, breakdown): (&mut CalcOutput, Option<&mut StatBreakdown>),
) {
    let input = outputs::SkillOutputs {
        env: ctx.env,
        db: ctx.db,
        main: ctx.main,
        setup: ctx.setup,
        enemy: ctx.enemy,
        constants,
        level_def: ctx.level_def,
        level,
        passes,
        comb,
        is_attack,
        combines_hits,
        show_average,
    };
    outputs::record(&input, out);
    if let Some(b) = breakdown {
        leech::capture(b, &input.hit_stats(), out);
    }
}
