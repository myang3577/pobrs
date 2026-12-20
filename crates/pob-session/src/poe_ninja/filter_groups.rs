//! The groups of filters that a search for similar builds shows, and the choice of filters in
//! them.

use super::SimilarBuildFilters;

/// A group of [`SimilarBuildFilters`], in display order in [`FilterGroup::ALL`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterGroup {
    /// [`SimilarBuildFilters::classes`].
    Classes,
    /// [`SimilarBuildFilters::main_skill`].
    MainSkill,
    /// [`SimilarBuildFilters::skills`].
    Skills,
    /// [`SimilarBuildFilters::supports`].
    Supports,
    /// [`SimilarBuildFilters::keystones`].
    Keystones,
    /// [`SimilarBuildFilters::uniques`].
    Uniques,
}

impl FilterGroup {
    /// Every group, in display order.
    pub const ALL: [Self; 6] = [
        Self::Classes,
        Self::MainSkill,
        Self::Skills,
        Self::Supports,
        Self::Keystones,
        Self::Uniques,
    ];

    /// The title of the group.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Classes => "Class/Ascendancy",
            Self::MainSkill => "Main skill",
            Self::Skills => "Other skills",
            Self::Supports => "Supports",
            Self::Keystones => "Keystones",
            Self::Uniques => "Unique items",
        }
    }
}

impl SimilarBuildFilters {
    /// The names of `group`.
    #[must_use]
    pub fn names(&self, group: FilterGroup) -> &[String] {
        match group {
            FilterGroup::Classes => &self.classes,
            FilterGroup::MainSkill => self.main_skill.as_slice(),
            FilterGroup::Skills => &self.skills,
            FilterGroup::Supports => &self.supports,
            FilterGroup::Keystones => &self.keystones,
            FilterGroup::Uniques => &self.uniques,
        }
    }

    /// Checks `name` of `group` in this selection of the filters `candidates`, or unchecks it. The
    /// group keeps the order of its candidates.
    pub fn set_checked(
        &mut self,
        candidates: &Self,
        (group, name): (FilterGroup, &str),
        checked: bool,
    ) {
        let selected = self.names(group);
        let names: Vec<String> = candidates
            .names(group)
            .iter()
            .filter(|candidate| {
                if candidate.as_str() == name {
                    checked
                } else {
                    selected.contains(candidate)
                }
            })
            .cloned()
            .collect();
        match group {
            FilterGroup::Classes => self.classes = names,
            FilterGroup::MainSkill => self.main_skill = names.into_iter().next(),
            FilterGroup::Skills => self.skills = names,
            FilterGroup::Supports => self.supports = names,
            FilterGroup::Keystones => self.keystones = names,
            FilterGroup::Uniques => self.uniques = names,
        }
    }
}
