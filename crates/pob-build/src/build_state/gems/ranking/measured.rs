//! Choice of which skill a gem in a skill group is measured against.
//!
//! Both gem ranking and the gem choice preview call [`measured_build_for_gem`] so that the list
//! and its preview always compare the same skill.

use std::sync::Arc;

use pob_core::build_xml::BuildDocument;

use super::GemRankStat;
use crate::build_state::edit::not_found;
use crate::{BuildError, GameData, UnifiedCalcOutput, evaluate_build};

/// The build document and its baseline output on which a gem in a skill group is measured for a
/// stat, plus the evaluated group output when the group differed from the build's main skill and
/// was checked for damage.
pub(in crate::build_state::gems) struct MeasuredBuild {
    pub(in crate::build_state::gems) doc: BuildDocument,
    pub(in crate::build_state::gems) output: Arc<UnifiedCalcOutput>,
    pub(super) group_output: Option<Arc<UnifiedCalcOutput>>,
}

/// Whether a support gem of a group is measured on its own group for `stat`: when `stat` measures
/// skill damage and the group has positive damage for it. Else it is measured on the main skill of
/// the build.
pub(in crate::build_state::gems) fn support_uses_group(
    stat: GemRankStat,
    group_output: &UnifiedCalcOutput,
) -> bool {
    stat.is_skill_damage()
        && stat
            .resolve(group_output)
            .is_some_and(|(_, value)| value > 0.0)
}

/// The build and its baseline calculation on which a gem in `group_index` is measured for `stat`.
///
/// A support is measured with the skill of its own group when that group has damage for `stat`,
/// and else with the main skill of the build. An active gem is measured with the main skill of the
/// build. Both gem ranking and the gem choice preview use this function.
pub(in crate::build_state::gems) fn measured_build_for_gem(
    doc: &BuildDocument,
    game_data: &GameData,
    group_index: usize,
    is_support: bool,
    stat: GemRankStat,
    eval_build: impl FnOnce() -> Result<Arc<UnifiedCalcOutput>, BuildError>,
) -> Result<MeasuredBuild, BuildError> {
    let group_slot = u32::try_from(group_index + 1)
        .map_err(|_| not_found(format_args!("skill group {group_index}")))?;
    if !is_support || doc.meta.main_socket_group == group_slot || !stat.is_skill_damage() {
        return Ok(MeasuredBuild {
            doc: doc.clone(),
            output: eval_build()?,
            group_output: None,
        });
    }
    let mut group_doc = doc.clone();
    group_doc.meta.main_socket_group = group_slot;
    let group_output = Arc::new(evaluate_build(&group_doc, game_data)?);
    if support_uses_group(stat, &group_output) {
        Ok(MeasuredBuild {
            doc: group_doc,
            output: group_output,
            group_output: None,
        })
    } else {
        Ok(MeasuredBuild {
            doc: doc.clone(),
            output: eval_build()?,
            group_output: Some(group_output),
        })
    }
}
