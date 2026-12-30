//! The skills that an item or a passive grants.

use pob_build::{GameData, GemPick, GemTooltip, gem_tooltip};
use pob_core::tree_annotations::NodeGrantedSkill;

use crate::SessionError;

/// The tooltip of each of `skills` at its level, by the ID of the skill.
pub(super) fn granted_skills(
    game_data: &GameData,
    skills: &[NodeGrantedSkill],
) -> Result<Vec<(String, GemTooltip)>, SessionError> {
    let skills = skills.iter().map(|skill| {
        let pick = GemPick {
            name: &skill.skill_id,
            gem_id: None,
            skill_id: Some(&skill.skill_id),
        };
        let tooltip = gem_tooltip(game_data, &pick, skill.level, 0)?;
        Ok((skill.skill_id.clone(), tooltip))
    });
    skills.collect()
}
