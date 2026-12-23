//! Character level that the allocated passive points need.

use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::GameConstants;
use pob_data_gen::tree::PassiveTreeData;

use super::allocation::allocation_counts;
use super::{UnifiedCalcOutput, active_spec, evaluate_shown_build};
use crate::{BuildError, GameData};

/// Level of `doc` when it follows the allocated points, or `None` when the user sets it.
/// `output` is the calculation of `doc`.
fn auto_level(
    doc: &BuildDocument,
    (tree, constants): (&PassiveTreeData, &GameConstants),
    output: &UnifiedCalcOutput,
) -> Option<u32> {
    doc.meta.character_level_auto_mode.then(|| {
        allocation_counts(doc, tree, constants, Some(output))
            .progress
            .required_level
    })
}

/// Calculates `doc`. When its level follows the allocated points, this sets the level first
/// (`Build:EstimatePlayerProgress`).
///
/// # Errors
///
/// Returns an error if the calculation fails.
pub(crate) fn evaluate_with_auto_level(
    doc: &mut BuildDocument,
    game_data: &GameData,
) -> Result<UnifiedCalcOutput, BuildError> {
    let output = evaluate_shown_build(doc, game_data)?;
    let version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
    let level = auto_level(
        doc,
        (game_data.tree_for_version(version)?, &game_data.constants),
        &output,
    );
    match level.filter(|&level| level != doc.meta.level) {
        Some(level) => {
            doc.meta.level = level;
            evaluate_shown_build(doc, game_data)
        }
        None => Ok(output),
    }
}
