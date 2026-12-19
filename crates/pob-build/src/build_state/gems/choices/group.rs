//! The active skills of a skill group, and the gems that have the choices about them.

use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_data_gen::game_data::GameDataBundle;

use super::super::{ActiveSkillOption, group_active_skill_options};
use crate::build_state::edit::active_skill_set_ref;

/// Index of a skill group and of a gem in the group.
pub(super) type GemPosition = (usize, usize);

/// An active skill of a skill group.
struct Skill {
    option: ActiveSkillOption,
    /// The gem that has the choices about the skill.
    gem: GemPosition,
}

/// The active skills of a skill group of the active skill set.
pub(crate) struct ChoiceGroup {
    /// Index of the group.
    pub(super) index: usize,
    skills: Vec<Skill>,
}

impl ChoiceGroup {
    /// `None` when the active skill set does not have the group.
    pub(crate) fn find(
        doc: &BuildDocument,
        data: &GameDataBundle,
        group_index: usize,
    ) -> Option<Self> {
        let group: &SkillGroup = active_skill_set_ref(doc)?.groups.get(group_index)?;
        let options = group_active_skill_options(doc.game, Some(data), group);
        let skills = options
            .into_iter()
            .map(|option| Skill {
                gem: (group_index, option.gem_index),
                option,
            })
            .collect();
        Some(Self {
            index: group_index,
            skills,
        })
    }

    /// Number of active skills of the group.
    pub(super) const fn skill_count(&self) -> usize {
        self.skills.len()
    }

    /// The skill that the position `selected` selects, and the gem that has its choices.
    pub(super) fn skill(&self, selected: u32) -> Option<(&ActiveSkillOption, GemPosition)> {
        let last = self.skills.len().checked_sub(1)?;
        let index = usize::try_from(selected).ok()?.saturating_sub(1);
        let skill = &self.skills[index.min(last)];
        Some((&skill.option, skill.gem))
    }
}
