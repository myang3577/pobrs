//! The skill that the Calcs tab calculates.

use std::borrow::Cow;

use pob_core::CalcMode;
use pob_core::build_xml::BuildDocument;
use serde::{Deserialize, Serialize};

use crate::state::{active_skill_set_ref, find_choice_group, swap_calcs_choices};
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

/// Returns `doc` with the main skill of `target`.
pub(super) fn targeted_doc<'a>(
    doc: &'a BuildDocument,
    bundle: &GameBundle,
    target: &CalcsSkillTarget,
) -> Result<Cow<'a, BuildDocument>, AppError> {
    let Some(group_index) = target.group_index else {
        return Ok(Cow::Borrowed(doc));
    };
    find_choice_group(doc, &bundle.data, group_index)?;
    let mut copy = doc.clone();
    swap_calcs_choices(&mut copy, group_index);
    copy.meta.main_socket_group = u32::try_from(group_index + 1)
        .map_err(|_| AppError::InvalidInput(format!("skill group {group_index} is too large")))?;
    Ok(Cow::Owned(copy))
}
