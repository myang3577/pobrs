//! The skill that the Calcs tab calculates.

use pob_core::CalcMode;
use pob_core::build_xml::BuildDocument;
use serde::{Deserialize, Serialize};

use crate::state::{active_skill_set_ref, find_choice_group};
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

/// The group number of the Calcs tab, at most the number of groups of the active skill set, as a
/// calculation of upstream in `CALCS` mode keeps it (`CalcSetup.lua`).
#[must_use]
pub(crate) fn calcs_skill_number(doc: &BuildDocument) -> u32 {
    let count = active_skill_set_ref(doc).map_or(0, |set| set.groups.len());
    let last = u32::try_from(count.max(1)).unwrap_or(u32::MAX);
    doc.calcs.skill_number.clamp(1, last)
}

impl CalcsSkillTarget {
    /// The target of the saved state of the Calcs tab (`<Calcs>`). The main group is `None`.
    #[must_use]
    pub fn saved(doc: &BuildDocument) -> Self {
        let calcs = &doc.calcs;
        let number = calcs_skill_number(doc);
        let group = number.checked_sub(1).and_then(|i| usize::try_from(i).ok());
        Self {
            group_index: group.filter(|_| number != doc.meta.main_socket_group),
            show_minion: calcs.show_minion.unwrap_or(false),
            mode: calcs.buff_mode,
        }
    }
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
