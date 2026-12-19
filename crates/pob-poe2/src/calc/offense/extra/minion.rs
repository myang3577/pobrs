//! Calculation of a minion (`CalcPerform.lua:3586-3593`). It uses the calculations of the player.

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::ModQueries;
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;

use crate::calc::offense::dot::SkillSummary;
use crate::calc::offense::{SkillEvaluation, evaluate_skill};
use crate::calc::output::CalcOutput;
use crate::calc::skill::minions::Minion;
use crate::calc::{config, defense, ehp};

/// Calculates the stats of `minion` into `out`. The estimations of its effective hit pool are
/// optional, because they have no effect on its damage.
pub(in crate::calc::offense) fn calculate_minion(
    minion: &mut Minion<'_>,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    with_hit_pool: bool,
    out: &mut CalcOutput,
    queries: Option<&mut ModQueries<'_>>,
) -> SkillSummary {
    let env = &mut minion.env;
    config::calculate_charges(env, &pob_core::mod_db::EvalConfig::default(), out, false);
    config::apply_minion_effects(env);
    config::calculate_charges(env, &pob_core::mod_db::EvalConfig::default(), out, true);
    defense::calculate_minion(env, doc, out);
    if with_hit_pool {
        ehp::calculate_recovery(env, out);
        ehp::calculate_reservations(env, out);
        ehp::calculate_life_recoverable(env, out);
        ehp::emit_misc_defense(env, out);
        ehp::calculate(env, constants, out, None);
    }
    let action_speed = out.number("ActionSpeedMod").unwrap_or(1.0);
    let (summary, _) = evaluate_skill(
        &minion.env,
        &minion.main_skill(),
        None,
        data,
        constants,
        action_speed,
        SkillEvaluation {
            stats: Some(out),
            queries,
            ..SkillEvaluation::default()
        },
    );
    summary
}
