//! The skill that the Calcs tab calculates.

use pob_core::CalcMode;
use pob_core::build_xml::BuildDocument;
use serde::{Deserialize, Serialize};

use crate::state::find_choice_group;
use crate::{AppError, GameBundle};

/// What the Calcs tab calculates.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalcsSkillTarget {
    /// Zero-based index in the active skill set of the skill group to calculate in place of the
    /// main group, with the choices of the Calcs tab. `None` for the main output.
    pub group_index: Option<usize>,
    /// Shows the minion of the skill in place of the player.
    #[serde(default)]
    pub show_minion: bool,
    /// Effects that the calculation includes.
    #[serde(default)]
    pub mode: CalcMode,
}

/// Returns an error when `target` selects a group that `doc` does not have.
pub(super) fn check_target(
    doc: &BuildDocument,
    bundle: &GameBundle,
    target: &CalcsSkillTarget,
) -> Result<(), AppError> {
    if let Some(group_index) = target.group_index {
        find_choice_group(doc, &bundle.data, group_index)?;
    }
    Ok(())
}
