//! Stat changes of a skill group or gem edit, for the stat comparisons of the Skills tab tooltips
//! (`SkillsTab.lua` `groupEnabled`, gem `enabled`, and gem `quality` tooltips, and the gem list of
//! `GemSelectControl.lua`).

use pob_core::build_xml::GemSpec;

use super::place_gem;
use crate::build_state::BuildState;
use crate::build_state::edit::{not_found, skill_group_mut};
use crate::build_state::gems::ranking::measured_build_for_gem;
use crate::build_state::gems::{GemPick, GemRankStat, gem_is_support};
use crate::evaluate::stat_deltas;
use crate::{BuildError, PreviewStatDelta, evaluate_build};

/// The quality that the stat comparison of the gem quality tooltip sets.
const PREVIEW_GEM_QUALITY: u32 = 20;

/// An edit of the active skill set to compare with the build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillEditPreview {
    /// Enable or disable a skill group.
    ToggleGroup {
        /// 0-based index of the group.
        group_index: usize,
    },
    /// Enable or disable a gem.
    ToggleGem {
        /// 0-based index of the group.
        group_index: usize,
        /// 0-based index of the gem in the group.
        gem_index: usize,
    },
    /// Set the quality of a gem to [`PREVIEW_GEM_QUALITY`].
    GemQuality {
        /// 0-based index of the group.
        group_index: usize,
        /// 0-based index of the gem in the group.
        gem_index: usize,
    },
    /// Choose a gem in a gem slot: it replaces the gem of the slot, or is added in the slot after
    /// the last gem.
    ChooseGem {
        /// 0-based index of the group.
        group_index: usize,
        /// 0-based index of the gem slot. The gem count is the slot after the last gem.
        gem_index: usize,
        /// Upstream id of the chosen gem.
        gem_id: String,
    },
}

fn gem_mut(
    group: &mut pob_core::build_xml::SkillGroup,
    gem_index: usize,
) -> Result<&mut GemSpec, BuildError> {
    group
        .gems
        .get_mut(gem_index)
        .ok_or_else(|| not_found(format_args!("gem {gem_index}")))
}

impl BuildState {
    /// The changes of the display stats that `edit` makes. It does not change the build or
    /// record an undo step.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the game data is not loaded, the group or the gem
    /// does not exist, or the calculation fails.
    pub fn preview_skill_edit(
        &self,
        edit: SkillEditPreview,
    ) -> Result<Vec<PreviewStatDelta>, BuildError> {
        if let SkillEditPreview::ChooseGem {
            group_index,
            gem_index,
            gem_id,
        } = edit
        {
            return self.preview_choose_gem(group_index, gem_index, &gem_id);
        }
        self.preview_edit(|_game_data, candidate| {
            match edit {
                SkillEditPreview::ToggleGroup { group_index } => {
                    let group = skill_group_mut(candidate, group_index)?;
                    group.enabled = !group.enabled;
                }
                SkillEditPreview::ToggleGem {
                    group_index,
                    gem_index,
                } => {
                    let gem = gem_mut(skill_group_mut(candidate, group_index)?, gem_index)?;
                    gem.enabled = !gem.enabled;
                }
                SkillEditPreview::GemQuality {
                    group_index,
                    gem_index,
                } => {
                    let gem = gem_mut(skill_group_mut(candidate, group_index)?, gem_index)?;
                    gem.quality = Some(PREVIEW_GEM_QUALITY);
                }
                SkillEditPreview::ChooseGem { .. } => unreachable!(),
            }
            Ok(true)
        })
    }

    /// Preview of choosing `gem_id` in `(group_index, gem_index)`, measured on the same skill that
    /// gem ranking uses for that gem and group.
    fn preview_choose_gem(
        &self,
        group_index: usize,
        gem_index: usize,
        gem_id: &str,
    ) -> Result<Vec<PreviewStatDelta>, BuildError> {
        let _ = self.gem_ranking_key(group_index, gem_index)?;
        let (doc, game_data) = self.active_build_and_data()?;
        let pick = GemPick {
            name: "",
            gem_id: Some(gem_id),
            skill_id: None,
        };
        let gem = self
            .chosen_gem(group_index, gem_index, &pick)?
            .ok_or_else(|| BuildError::InvalidInput(format!("unknown gem {gem_id}")))?;
        let is_support = gem_is_support(Some(&game_data.data), &gem);
        let stat = GemRankStat::from_sort_field(doc.gem_options.sort_gems_by_dps_field);
        let measured =
            measured_build_for_gem(doc, game_data, group_index, is_support, stat, || {
                self.evaluate_cached_output(doc, game_data)
            })?;
        let mut candidate = measured.doc;
        place_gem(
            skill_group_mut(&mut candidate, group_index)?,
            gem_index,
            gem,
        )?;
        let after = evaluate_build(&candidate, game_data)?;
        Ok(stat_deltas(&game_data.display, &measured.output, &after))
    }
}
