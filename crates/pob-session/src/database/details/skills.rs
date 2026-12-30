//! The skills that an item or a passive grants.

use pob_build::{GameData, GemPick, GemTooltip, gem_tooltip};
use pob_core::tree_annotations::NodeGrantedSkill;

use pob_data_gen::game_data::TattooDef;

use crate::SessionError;

/// The trigger condition can span several lines. Only the skill name and level precede it.
pub(super) fn tattoo_skill(data: &GameData, tattoo: &TattooDef) -> Option<NodeGrantedSkill> {
    let trigger = tattoo.stats.first()?.strip_prefix("Trigger level ")?;
    let (level, name) = trigger.split_once(' ')?;
    let (name, _) = name.split_once(" Skill ")?;
    let skill = data.data.skills.iter().find(|skill| skill.name == name)?;
    Some(NodeGrantedSkill {
        skill_id: skill.id.clone(),
        level: level.parse().ok()?,
    })
}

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
