//! Calculations with a changed client constant, for the tests that read a game fact from the
//! client tables.

use pob_data_gen::constants::Poe2Constants;
use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

use super::{build_inputs, calc_output, standard_constants};

/// Calculates a build with the `skills`, the skill groups `skill_block`, and the config
/// `config_block`, after `change` edits the standard constants.
pub(crate) fn eval_with_constants(
    skills: &Value,
    blocks: (&str, &str),
    change: impl FnOnce(&mut Poe2Constants),
) -> Result<CalcOutput, String> {
    let data = json!({ "gems": [], "bases": [], "skills": skills });
    eval_data_with_constants(&data, blocks, change)
}

/// Calculates a build with the game data tables of `data`, the skill groups `skill_block`, and
/// the config `config_block`, after `change` edits the standard constants.
pub(crate) fn eval_data_with_constants(
    data: &Value,
    (skill_block, config_block): (&str, &str),
    change: impl FnOnce(&mut Poe2Constants),
) -> Result<CalcOutput, String> {
    let mut constants = standard_constants()?;
    change(&mut constants);
    let (doc, tree, data) = build_inputs(data, "", "", skill_block, config_block)?;
    calc_output(&doc, &tree, &data, &constants)
}
