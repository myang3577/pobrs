//! The groups of filters that a search for similar builds shows, and the choice of filters in
//! them.

use super::{SimilarBuildFilters, SkillFilter};

/// A group of names in [`SimilarBuildFilters`], in display order in [`FilterGroup::ALL`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterGroup {
    /// [`SimilarBuildFilters::classes`].
    Classes,
    /// [`SimilarBuildFilters::keystones`].
    Keystones,
    /// [`SimilarBuildFilters::uniques`].
    Uniques,
}

impl FilterGroup {
    /// Every group, in display order.
    pub const ALL: [Self; 3] = [Self::Classes, Self::Keystones, Self::Uniques];

    /// The title of the group.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Classes => "Class/Ascendancy",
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
            FilterGroup::Keystones => &self.keystones,
            FilterGroup::Uniques => &self.uniques,
        }
    }

    /// The filter of the skill gem `name`.
    #[must_use]
    pub fn skill(&self, name: &str) -> Option<&SkillFilter> {
        self.skills.iter().find(|skill| skill.name == name)
    }

    /// Whether the support gem `support` of the skill gem `skill` is in these filters.
    #[must_use]
    pub fn has_support(&self, skill: &str, support: &str) -> bool {
        self.skill(skill)
            .is_some_and(|skill| skill.supports.iter().any(|name| name == support))
    }

    /// Checks `name` of `group` in this selection of the filters `candidates`, or unchecks it. The
    /// group keeps the order of its candidates.
    pub fn set_checked(
        &mut self,
        candidates: &Self,
        (group, name): (FilterGroup, &str),
        checked: bool,
    ) {
        let names = choose(candidates.names(group), self.names(group), name, checked);
        match group {
            FilterGroup::Classes => self.classes = names,
            FilterGroup::Keystones => self.keystones = names,
            FilterGroup::Uniques => self.uniques = names,
        }
    }

    /// Checks the skill gem `name`, or unchecks it together with its support gems.
    pub fn set_skill_checked(&mut self, candidates: &Self, name: &str, checked: bool) {
        self.skills = candidates
            .skills
            .iter()
            .filter_map(|candidate| {
                let selected = self.skill(&candidate.name).cloned();
                if candidate.name != name {
                    selected
                } else if checked {
                    Some(selected.unwrap_or_else(|| candidate.without_supports()))
                } else {
                    None
                }
            })
            .collect();
    }

    /// Checks the support gem `support` of the skill gem `skill`, or unchecks it. A checked support
    /// gem also checks its skill, because poe.ninja finds it only with the skill.
    pub fn set_support_checked(
        &mut self,
        candidates: &Self,
        (skill, support): (&str, &str),
        checked: bool,
    ) {
        if checked {
            self.set_skill_checked(candidates, skill, true);
        }
        let selected = self.skills.iter_mut().find(|other| other.name == skill);
        if let Some((selected, candidate)) = selected.zip(candidates.skill(skill)) {
            selected.supports = choose(&candidate.supports, &selected.supports, support, checked);
        }
    }
}

/// The names of `selected` with `name` added or removed, in the order of `candidates`.
fn choose(candidates: &[String], selected: &[String], name: &str, checked: bool) -> Vec<String> {
    candidates
        .iter()
        .filter(|candidate| {
            if candidate.as_str() == name {
                checked
            } else {
                selected.contains(candidate)
            }
        })
        .cloned()
        .collect()
}
