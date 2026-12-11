//! The socket groups whose skills upstream creates (`CalcSetup.lua:1825`).

use pob_core::build_xml::{BuildDocument, SkillGroup};

use super::super::super::buffs::gems;
use super::MainSkill;

/// Position of the main socket group in the active skill set (`build.mainSocketGroup`, clamped).
pub(in crate::calc) fn main_group_index(doc: &BuildDocument) -> Option<usize> {
    let count = gems::active_skill_set(doc)?.groups.len();
    let index = usize::try_from(doc.meta.main_socket_group).unwrap_or(1);
    (count > 0).then(|| index.clamp(1, count) - 1)
}

/// The main socket group, and the enabled groups of the active weapon set, with their positions.
/// The main group has skills even when it is disabled or in the other weapon set.
pub(in crate::calc) fn skill_groups(
    doc: &BuildDocument,
) -> impl Iterator<Item = (usize, &SkillGroup)> {
    let main = main_group_index(doc);
    let use_second = gems::use_second_weapon_set(doc);
    gems::active_skill_set(doc)
        .into_iter()
        .flat_map(|set| set.groups.iter().enumerate())
        .filter(move |(index, group)| {
            Some(*index) == main
                || (group.enabled && gems::slot_in_active_set(group.slot.as_deref(), use_second))
        })
}

impl MainSkill<'_> {
    /// Position of the gem of the skill in its socket group.
    pub(in crate::calc) fn gem_index(&self) -> Option<usize> {
        let gem = self.gem?;
        self.group?
            .gems
            .iter()
            .position(|other| std::ptr::eq(other, gem))
    }
}
