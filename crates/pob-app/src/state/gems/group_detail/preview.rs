//! Stat changes of a skill group or gem edit, for the stat comparisons of the Skills tab tooltips
//! (`SkillsTab.lua` `groupEnabled`, gem `enabled`, and gem `quality` tooltips, and the gem list of
//! `GemSelectControl.lua`).

use pob_core::build_xml::GemSpec;
use serde::{Deserialize, Serialize};

use super::place_gem;
use crate::evaluate::stat_deltas;
use crate::state::AppState;
use crate::state::edit::{not_found, skill_group_mut};
use crate::state::gems::GemPick;
use crate::{AppError, StatDelta, evaluate_build};

/// The quality that the stat comparison of the gem quality tooltip sets.
const PREVIEW_GEM_QUALITY: u32 = 20;

/// An edit of the active skill set to compare with the build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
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
) -> Result<&mut GemSpec, AppError> {
    group
        .gems
        .get_mut(gem_index)
        .ok_or_else(|| not_found(format_args!("gem {gem_index}")))
}

impl AppState {
    /// The changes of the display stats that `edit` makes. It does not change the build or
    /// record an undo step.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the game data is not loaded, the group or the gem
    /// does not exist, or the calculation fails.
    pub fn preview_skill_edit(&self, edit: SkillEditPreview) -> Result<Vec<StatDelta>, AppError> {
        let doc = self.active_build_ref()?;
        let bundle = self
            .bundle(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        let mut preview = doc.clone();
        match edit {
            SkillEditPreview::ChooseGem {
                group_index,
                gem_index,
                gem_id,
            } => {
                let pick = GemPick {
                    name: "",
                    gem_id: Some(&gem_id),
                    skill_id: None,
                };
                let gem = self
                    .chosen_gem(group_index, gem_index, &pick)?
                    .ok_or_else(|| AppError::InvalidInput(format!("unknown gem {gem_id}")))?;
                place_gem(skill_group_mut(&mut preview, group_index)?, gem_index, gem)?;
            }
            SkillEditPreview::ToggleGroup { group_index } => {
                let group = skill_group_mut(&mut preview, group_index)?;
                group.enabled = !group.enabled;
            }
            SkillEditPreview::ToggleGem {
                group_index,
                gem_index,
            } => {
                let gem = gem_mut(skill_group_mut(&mut preview, group_index)?, gem_index)?;
                gem.enabled = !gem.enabled;
            }
            SkillEditPreview::GemQuality {
                group_index,
                gem_index,
            } => {
                let gem = gem_mut(skill_group_mut(&mut preview, group_index)?, gem_index)?;
                gem.quality = Some(PREVIEW_GEM_QUALITY);
            }
        }
        let before = self.evaluate_cached_output(doc, bundle)?;
        let after = evaluate_build(&preview, bundle)?;
        Ok(stat_deltas(&bundle.display, &before, &after))
    }
}
