//! `PoE` 2 headless calculation pipeline (`CalcSetup`, `CalcDefence`, and `CalcOffence` upstream).
//!
//! [`calculate_build`] reads a parsed build, the passive tree, and the game data. It returns the
//! `mainOutput` stats that upstream `PoB` 2 writes to its golden files. The pipeline covers
//! character setup, attributes, life, mana, spirit, defences, and the core offence stats of the
//! main skill. Stats that need unported upstream features are absent from the output.

mod buffs;
mod config;
mod conversion;
mod damage;
mod defence;
mod ehp;
mod items;
mod lines;
mod offence;
mod output;
mod setup;
mod skill;
mod stat_map;
mod tree;

use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

pub use output::{CalcOutput, CalcResult};
pub(crate) use skill::skill_type_id;

/// Highest character level `PoB` calculates.
const MAX_LEVEL: u32 = 100;

/// Calculates the `mainOutput` stats of the active setup of `doc`.
///
/// Unknown classes, nodes, items, and unreadable modifier lines do not stop the calculation.
/// Each one adds a message to [`CalcResult::warnings`].
#[must_use]
pub fn calculate_build(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
) -> CalcResult {
    calculate(doc, tree, data, None)
}

/// Like [`calculate_build`], and adds the stats that need the game constants: evade chances,
/// damage reduction, maximum hit, and effective hit pool.
#[must_use]
pub fn calculate_build_with_constants(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    constants: &GameConstantsBundle,
) -> CalcResult {
    calculate(doc, tree, data, Some(constants))
}

fn calculate(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
) -> CalcResult {
    let mut env = setup::build_env(doc, tree, data, constants);
    buffs::apply_buffs(&mut env, doc, data, constants);
    config::apply_buff_effects(&mut env);
    let mut out = CalcOutput::default();
    config::calculate_charges(&mut env, &mut out, false);
    defence::calculate(&mut env, &mut out);
    config::calculate_charges(&mut env, &mut out, true);
    ehp::calculate_recovery(&env, &mut out);
    ehp::calculate_reservations(&env, &mut out);
    ehp::emit_misc_defence(&env, &mut out);
    if let Some(constants) = constants {
        ehp::calculate(&env, constants, &mut out);
    }
    offence::calculate(&env, doc, data, constants, &mut out);
    CalcResult {
        output: out,
        warnings: env.warnings,
    }
}
