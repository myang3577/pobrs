//! `PoE` 2 headless calculation pipeline (`CalcSetup`, `CalcDefence`, and `CalcOffence` upstream).
//!
//! [`calculate_build`] reads a parsed build, the passive tree, and the game data. It returns the
//! `mainOutput` stats that upstream `PoB` 2 writes to its golden files. The pipeline covers
//! character setup, attributes, life, mana, spirit, defences, and the core offence stats of the
//! main skill. Stats that need unported upstream features are absent from the output.

mod config;
mod defence;
mod items;
mod lines;
mod offence;
mod output;
mod setup;
mod tree;

use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

pub use output::{CalcOutput, CalcResult};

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
    let mut env = setup::build_env(doc, tree, data);
    let mut out = CalcOutput::default();
    defence::calculate(&mut env, &mut out);
    offence::calculate(&env, doc, data, &mut out);
    CalcResult {
        output: out,
        warnings: env.warnings,
    }
}
