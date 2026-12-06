//! `PoE` 1 headless calculation pipeline.
//!
//! Follows `CalcSetup`, `CalcPerform`, `CalcDefence`, and `CalcOffence` in `PathOfBuilding`.
//! Known gaps: minions, threshold radius jewels, Abyss timeless jewels, damage over time,
//! ailments,
//! dual-wielding weapon alternation, enemy modifier lists (curses, exposure),
//! and the iterative `TotalEHP` pools (only life, energy
//! shield, and mind over matter are modelled).

mod buffs;
mod cluster;
mod config;
pub(crate) mod constants;
mod defence;
mod enemy;
mod error;
mod gear;
mod modlib;
mod offence;
mod output;
mod setup;
mod shrines;
mod weapon;

pub use error::{CalcError, CalcResult};
pub use output::Poe1CalcOutput;

use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::GameConstantsBundle;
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
    calculate_build_with_constants(doc, tree, data, None)
}

/// Like [`calculate_build`], with game constants for skill stat mapping and monster tables.
///
/// # Errors
///
/// Returns an error when the document is not a `PoE` 1 build or its class cannot be found in the
/// passive tree.
pub fn calculate_build_with_constants(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
) -> CalcResult {
    let mut env = setup::build_env(doc, tree, data, constants)?;
    let mut out = Poe1CalcOutput::default();
    defence::calculate(&mut env, &mut out);
    offence::calculate(&env, &mut out);
    Ok(out)
}
