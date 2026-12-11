//! Calculation of the build for the Calcs tab, with another main skill than the main output.

use std::borrow::Cow;

use pob_core::breakdown::StatBreakdown;
use pob_core::build_xml::BuildDocument;
use serde::Deserialize;

use super::{UnifiedCalcOutput, evaluate_build, resolve_eval_tree, stat_breakdown};
use crate::state::{find_choice_group, swap_calcs_choices};
use crate::{AppError, GameBundle};

/// Skill group that the Calcs tab calculates in place of the main group, with the choices of the
/// Calcs tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct CalcsSkillTarget {
    /// Zero-based skill group index in the active skill set.
    pub group_index: usize,
}

/// Returns `doc` with the main skill of `target`.
fn targeted_doc<'a>(
    doc: &'a BuildDocument,
    bundle: &GameBundle,
    target: Option<CalcsSkillTarget>,
) -> Result<Cow<'a, BuildDocument>, AppError> {
    let Some(CalcsSkillTarget { group_index }) = target else {
        return Ok(Cow::Borrowed(doc));
    };
    let choices = find_choice_group(doc, &bundle.data, group_index)?;
    let mut copy = doc.clone();
    swap_calcs_choices(&mut copy, group_index, &choices);
    copy.meta.main_socket_group = u32::try_from(group_index + 1)
        .map_err(|_| AppError::InvalidInput(format!("skill group {group_index} is too large")))?;
    Ok(Cow::Owned(copy))
}

/// Calculates `doc` with the main skill of `target`, without changing `doc`.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] when the group of `target` does not exist, and the errors of
/// [`evaluate_build`].
pub fn evaluate_calcs_target(
    doc: &BuildDocument,
    bundle: &GameBundle,
    target: CalcsSkillTarget,
) -> Result<UnifiedCalcOutput, AppError> {
    resolve_eval_tree(doc, bundle)?;
    evaluate_build(&*targeted_doc(doc, bundle, Some(target))?, bundle)
}

/// Calculates the modifier breakdown of one stat of `doc` with the main skill of `target`, or of
/// the build, without changing `doc`.
///
/// # Errors
///
/// Returns the errors of [`evaluate_calcs_target`] and [`stat_breakdown`].
pub fn stat_breakdown_for_target(
    doc: &BuildDocument,
    bundle: &GameBundle,
    stat: &str,
    target: Option<CalcsSkillTarget>,
) -> Result<Option<StatBreakdown>, AppError> {
    resolve_eval_tree(doc, bundle)?;
    stat_breakdown(&*targeted_doc(doc, bundle, target)?, bundle, stat)
}
