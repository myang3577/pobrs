//! The skills of a skill group, and where the build saves the choices about them.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_data_gen::game_data::GameDataBundle;

use super::super::{ActiveSkillOption, group_active_skill_options};
use crate::state::edit::active_skill_set_ref;

/// Index of a skill group and of a gem in the group.
pub(super) type GemPosition = (usize, usize);

/// An active skill of a skill group.
struct Skill {
    option: ActiveSkillOption,
    /// The gem that has the choices about the skill.
    gem: GemPosition,
}

/// The skill group that the calculation uses for a skill group: the group, or the plain group that
/// adopts it (`PoE` 2).
pub(crate) struct ChoiceGroup {
    /// Index of the group that has the choice of the active skill.
    pub(super) index: usize,
    /// Active skills that the group at `index` selects from.
    skills: Vec<Skill>,
    /// Active skills of the requested group.
    own_skills: Vec<Skill>,
}

fn skills(
    game: Game,
    data: &GameDataBundle,
    group: &SkillGroup,
    position: impl Fn(usize) -> GemPosition,
) -> Vec<Skill> {
    let options = group_active_skill_options(game, Some(data), group);
    let with_gem = |option: ActiveSkillOption| Skill {
        gem: position(option.gem_index),
        option,
    };
    options.into_iter().map(with_gem).collect()
}

fn adopting_group(
    doc: &BuildDocument,
    data: &GameDataBundle,
    group_index: usize,
) -> Option<pob_poe2::calc::AdoptingGroup> {
    (doc.game == Game::Poe2)
        .then(|| pob_poe2::calc::adopting_group(doc, data, group_index))
        .flatten()
}

/// The gem that has the choices about the gem at `position`.
pub(super) fn choice_gem(
    doc: &BuildDocument,
    data: &GameDataBundle,
    position: GemPosition,
) -> GemPosition {
    let (group_index, gem_index) = position;
    adopting_group(doc, data, group_index)
        .and_then(|adopting| adopting.granted_gems.get(gem_index).copied())
        .unwrap_or(position)
}

impl ChoiceGroup {
    /// `None` when the active skill set does not have the group.
    pub(crate) fn find(
        doc: &BuildDocument,
        data: &GameDataBundle,
        group_index: usize,
    ) -> Option<Self> {
        let group = active_skill_set_ref(doc)?.groups.get(group_index)?;
        let game = doc.game;
        let own = |gem| (group_index, gem);
        Some(match adopting_group(doc, data, group_index) {
            Some(adopting) => Self {
                index: adopting.index,
                skills: skills(game, data, &adopting.group, |gem| adopting.gems[gem]),
                own_skills: skills(game, data, group, |gem| adopting.granted_gems[gem]),
            },
            None => Self {
                index: group_index,
                skills: skills(game, data, group, own),
                own_skills: skills(game, data, group, own),
            },
        })
    }

    /// Number of active skills of the requested group.
    pub(super) const fn skill_count(&self) -> usize {
        self.own_skills.len()
    }

    /// The 1-based position that selects the 1-based skill `active` of the requested group.
    pub(super) fn select(&self, active: u32) -> Option<u32> {
        translate(&self.own_skills, &self.skills, active)
    }

    /// The 1-based skill of the requested group that the position `selected` selects.
    pub(super) fn selected(&self, selected: u32) -> Option<u32> {
        let last = u32::try_from(self.skills.len()).ok()?;
        translate(&self.skills, &self.own_skills, selected.min(last).max(1))
    }

    /// The skill that the position `selected` selects, and the gem that has its choices.
    pub(super) fn skill(&self, selected: u32) -> Option<(&ActiveSkillOption, GemPosition)> {
        let last = self.skills.len().checked_sub(1)?;
        let index = usize::try_from(selected).ok()?.saturating_sub(1);
        let skill = &self.skills[index.min(last)];
        Some((&skill.option, skill.gem))
    }
}

/// The 1-based position in `to` of the skill at the 1-based `position` in `from`.
fn translate(from: &[Skill], to: &[Skill], position: u32) -> Option<u32> {
    let index = usize::try_from(position).ok()?.checked_sub(1)?;
    let skill = from.get(index)?;
    let same =
        |other: &Skill| other.gem == skill.gem && other.option.skill_id == skill.option.skill_id;
    u32::try_from(to.iter().position(same)? + 1).ok()
}
