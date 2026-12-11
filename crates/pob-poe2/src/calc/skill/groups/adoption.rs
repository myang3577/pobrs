//! The plain group that stands for a saved group of an item skill.

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_data_gen::game_data::GameDataBundle;

use super::{active_set_index, same_granted_gem, with_item_groups};

/// The plain group that the calculation uses in place of an item-granted group.
pub struct AdoptingGroup {
    /// Index of the plain group in the active skill set.
    pub index: usize,
    /// The plain group with the gems of the granted group.
    pub group: SkillGroup,
    /// Where the build has each gem of `group`, as the index of its group and its index there.
    pub gems: Vec<(usize, usize)>,
    /// The same for the gem of `group` that stands for each gem of the granted group.
    pub granted_gems: Vec<(usize, usize)>,
}

/// The plain group that adopts the item-granted group at `granted_index` of the active skill set.
#[must_use]
pub fn adopting_group(
    doc: &BuildDocument,
    data: &GameDataBundle,
    granted_index: usize,
) -> Option<AdoptingGroup> {
    let set_index = active_set_index(doc)?;
    let groups = &doc.skill_sets[set_index].groups;
    let granted = groups.get(granted_index)?;
    let adopted = with_item_groups(doc, data, |_| true)?;
    let Some((merged_index, true)) = adopted.map_group_index(granted_index) else {
        return None;
    };
    let index = adopted.original_indices[merged_index]?;
    let group = adopted.doc.skill_sets[set_index].groups[merged_index].clone();
    let own_count = groups[index].gems.len();
    // The merge appends copies of the gems of the granted group and of the groups in its slot.
    let original = |gem: &GemSpec| {
        let find = |index: usize| {
            let found = groups[index].gems.iter().position(|other| other == gem);
            found.map(|position| (index, position))
        };
        find(granted_index).or_else(|| (0..groups.len()).find_map(find))
    };
    let gems: Vec<_> = (0..group.gems.len())
        .map(|gem| {
            if gem < own_count {
                Some((index, gem))
            } else {
                original(&group.gems[gem])
            }
        })
        .collect::<Option<_>>()?;
    let stand_in = |(position, gem): (usize, &GemSpec)| {
        if position == 0 {
            gems.first().copied()
        } else {
            let same = group.gems.iter().position(|g| same_granted_gem(g, gem))?;
            Some(gems[same])
        }
    };
    let granted_gems = granted.gems.iter().enumerate().map(stand_in);
    let granted_gems = granted_gems.collect::<Option<_>>()?;
    Some(AdoptingGroup {
        index,
        group,
        gems,
        granted_gems,
    })
}
