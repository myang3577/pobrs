//! `PoE` 1 headless calculation pipeline.
//!
//! Follows `CalcSetup`, `CalcPerform`, `CalcDefence`, and `CalcOffence` in `PathOfBuilding`.
//! Known gaps: support gem effects, buffs and auras, minions, flasks, jewel radius effects,
//! cluster jewels, conversion, damage over time, and enemy mitigation.

mod config;
mod constants;
mod defence;
mod enemy;
mod error;
mod gear;
mod modlib;
mod offence;
mod output;
mod setup;
mod weapon;

pub use error::{CalcError, CalcResult};
pub use output::Poe1CalcOutput;

use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

/// Calculates the `mainOutput` stats of the active build configuration.
///
/// # Errors
///
/// Returns an error when the document is not a `PoE` 1 build or its class cannot be found in the
/// passive tree.
pub fn calculate_build(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
) -> CalcResult {
    let mut env = setup::build_env(doc, tree, data)?;
    let mut out = Poe1CalcOutput::default();
    defence::calculate(&mut env, &mut out);
    offence::calculate(&env, &mut out);
    Ok(out)
}
