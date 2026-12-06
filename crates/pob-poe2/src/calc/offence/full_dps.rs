//! `FullDPS` aggregation across enabled skill groups (`CalcOffence.lua`).

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, KeywordFlags, ModDB, ModStore, ModType};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;

use super::super::setup::Env;
use super::super::skill::{self, MainSkill};
use super::evaluate_skill;

/// Computes `(FullDPS, FullDotDPS)` across all skill groups marked `include_in_full_dps`.
pub(super) fn compute_full_dps(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    action_speed: f64,
) -> (f64, f64) {
    let mut sum_hit_dps = 0.0;
    let mut max_bleed: f64 = 0.0;
    let mut max_ignite: f64 = 0.0;
    let mut max_burning: f64 = 0.0;
    let mut max_poison: f64 = 0.0;
    let mut max_caustic: f64 = 0.0;
    let mut max_corrupting_blood: f64 = 0.0;
    let mut sum_dot = 0.0;
    let mut best_cull: f64 = 1.0;

    for group in skill::active_groups(doc) {
        if !group.include_in_full_dps {
            continue;
        }
        for skill_entry in skill::group_active_skills(group, data) {
            let count = skill_entry
                .gem
                .map_or(1.0, |gem| f64::from(gem.count.max(1)));
            let (summary, level) = evaluate_skill(
                env,
                &skill_entry,
                group.slot.as_deref(),
                data,
                constants,
                action_speed,
                None,
            );
            sum_hit_dps += summary.total_dps * count;
            max_bleed = max_bleed.max(summary.bleed_dps);
            max_ignite = max_ignite.max(summary.ignite_dps);
            max_burning = max_burning.max(summary.burning_ground_dps);
            max_poison = max_poison.max(summary.poison_dps);
            max_caustic = max_caustic.max(summary.caustic_ground_dps);
            max_corrupting_blood = max_corrupting_blood.max(summary.corrupting_blood_dps);
            for triggered in corrupted_cries(&skill_entry, level, data) {
                let (summary, _) = evaluate_skill(
                    env,
                    &triggered,
                    group.slot.as_deref(),
                    data,
                    constants,
                    action_speed,
                    None,
                );
                max_corrupting_blood = max_corrupting_blood.max(summary.corrupting_blood_dps);
            }
            if summary.dot_can_stack {
                sum_dot += summary.total_dot * count;
            } else {
                sum_dot += summary.total_dot;
            }
            best_cull = best_cull.max(summary.cull_multiplier);
        }
    }
    let dot_cap = env.misc("DotDpsCap", super::ailments::DOT_DPS_CAP);
    let full_dot = (sum_dot
        + max_bleed
        + max_ignite
        + max_burning
        + max_poison
        + max_caustic
        + max_corrupting_blood)
        .min(dot_cap);
    let full_dps = (sum_hit_dps + full_dot) * best_cull;
    (full_dps, full_dot)
}

fn corrupted_cries<'a>(
    main: &MainSkill<'a>,
    level: u32,
    data: &'a GameDataBundle,
) -> impl Iterator<Item = MainSkill<'a>> {
    let mut types = main.skill.skill_types.iter().cloned().collect();
    let supports = if main.skill.skill_types.iter().any(|ty| ty == "Warcry") {
        skill::link_supports(main.group_gems, data, &mut types)
    } else {
        Vec::new()
    };
    let group_gems = main.group_gems;
    supports.into_iter().filter_map(move |(_, support)| {
        let skill = skill::gem_def(data, support)?
            .additional_granted_effect_ids
            .iter()
            .filter_map(|id| data.skill_by_id(id))
            .find(|effect| effect.id.starts_with("TriggeredCorruptingCry"))?;
        Some(MainSkill {
            skill,
            gem: None,
            group_gems,
            default_level: level,
        })
    })
}

pub(super) fn apply_corrupted_cry_mods(env: &Env, db: &mut ModDB<'_>, cfg: &EvalConfig) {
    if !db.flag(&["WarcryDamageAppliesToSkill"], cfg) {
        return;
    }
    let stacks = env
        .config
        .number("conditionCorruptingCryStages")
        .unwrap_or(10.0);
    db.state
        .set_multiplier("CorruptingCryStageAfterFirst", (stacks - 1.0).max(0.0));
    let warcry_cfg = EvalConfig {
        keyword_flags: KeywordFlags::WARCRY,
        ..EvalConfig::default()
    };
    for kind in [ModType::Inc, ModType::More] {
        for entry in db.tabulate(Some(kind), &["Damage"], &warcry_cfg) {
            let mut modifier = entry.source_mod;
            if modifier.keyword_flags.contains(KeywordFlags::WARCRY) {
                modifier.keyword_flags = KeywordFlags::from_bits(
                    modifier.keyword_flags.bits() & !KeywordFlags::WARCRY.bits(),
                );
                db.add_mod(modifier);
            }
        }
    }
}
