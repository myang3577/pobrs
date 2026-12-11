//! Calculation of the build with another main skill than the saved one.

use std::borrow::Cow;

use pob_core::Game;
use pob_core::breakdown::StatBreakdown;
use pob_core::build_xml::BuildDocument;
use serde::Deserialize;

use super::{UnifiedCalcOutput, evaluate_build, resolve_eval_tree, stat_breakdown};
use crate::state::{main_group_index, update_skill_choices};
use crate::{AppError, GameBundle, SkillChoicesUpdate};

/// Skill that the Calcs view calculates in place of the build's main skill. `None` fields keep
/// the values of the build.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct CalcsSkillTarget {
    /// Zero-based skill group index in the active skill set.
    pub group_index: Option<usize>,
    /// 1-based index of the active skill in the group, as in `main_active_skill`.
    pub active_skill: Option<u32>,
    /// Choices of the active skill.
    #[serde(flatten)]
    pub choices: SkillChoicesUpdate,
}

/// Returns `doc` with the main skill of `target`. A default target borrows `doc` unchanged.
fn targeted_doc<'a>(
    doc: &'a BuildDocument,
    bundle: &GameBundle,
    target: &CalcsSkillTarget,
) -> Result<Cow<'a, BuildDocument>, AppError> {
    if *target == CalcsSkillTarget::default() {
        return Ok(Cow::Borrowed(doc));
    }
    let mut copy = doc.clone();
    let group_index = target.group_index.unwrap_or_else(|| main_group_index(doc));
    update_skill_choices(
        &mut copy,
        bundle,
        group_index,
        target.active_skill,
        &target.choices,
    )?;
    copy.meta.main_socket_group = u32::try_from(group_index + 1)
        .map_err(|_| AppError::InvalidInput(format!("skill group {group_index} is too large")))?;
    if copy.game == Game::Poe2 {
        pob_poe2::calc::apply_adopted_group_target(&mut copy, &bundle.data);
    }
    Ok(Cow::Owned(copy))
}

/// Calculates `doc` with the main skill of `target`, without changing `doc`.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] when `target` selects a group, active skill, or skill
/// choice that does not exist, and the errors of [`evaluate_build`].
pub fn evaluate_calcs_target(
    doc: &BuildDocument,
    bundle: &GameBundle,
    target: &CalcsSkillTarget,
) -> Result<UnifiedCalcOutput, AppError> {
    resolve_eval_tree(doc, bundle)?;
    evaluate_build(&*targeted_doc(doc, bundle, target)?, bundle)
}

/// Calculates the modifier breakdown of one stat of `doc` with the main skill of `target`, without
/// changing `doc`.
///
/// # Errors
///
/// Returns the errors of [`evaluate_calcs_target`] and [`stat_breakdown`].
pub fn stat_breakdown_for_target(
    doc: &BuildDocument,
    bundle: &GameBundle,
    stat: &str,
    target: &CalcsSkillTarget,
) -> Result<Option<StatBreakdown>, AppError> {
    resolve_eval_tree(doc, bundle)?;
    stat_breakdown(&*targeted_doc(doc, bundle, target)?, bundle, stat)
}
