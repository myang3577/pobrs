//! The skill that the Calcs tab calculates.

use std::borrow::Cow;

use pob_core::CalcMode;
use pob_core::build_xml::BuildDocument;
use serde::{Deserialize, Serialize};

use crate::state::{find_choice_group, swap_calcs_choices};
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

/// Returns `doc` with the main skill of `target`.
pub(super) fn targeted_doc<'a>(
    doc: &'a BuildDocument,
    bundle: &GameBundle,
    target: &CalcsSkillTarget,
) -> Result<Cow<'a, BuildDocument>, AppError> {
    let Some(group_index) = target.group_index else {
        return Ok(Cow::Borrowed(doc));
    };
    let choices = find_choice_group(doc, &bundle.data, group_index)?;
    let mut copy = doc.clone();
    swap_calcs_choices(&mut copy, group_index, &choices);
    copy.meta.main_socket_group = u32::try_from(group_index + 1)
        .map_err(|_| AppError::InvalidInput(format!("skill group {group_index} is too large")))?;
    Ok(Cow::Owned(copy))
}
