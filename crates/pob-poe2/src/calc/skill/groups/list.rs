//! The socket groups of the active skill set while the granted skills get their groups.

use pob_core::build_xml::{BuildDocument, SkillGroup};

use super::add_gem;

/// The groups of the active skill set while the skills of passives, items, explosions, and Thorns
/// get their groups. Each step marks the groups that its skills have (`markList`), and
/// [`GrantedGroups::remove_unmarked`] then removes the other granted groups
/// (`CalcSetup.lua:1914-2152`).
pub(in crate::calc) struct GrantedGroups {
    pub(super) groups: Vec<SkillGroup>,
    /// Index that each group has in the original build. `None` for a new group.
    pub(super) original_indices: Vec<Option<usize>>,
    /// Whether a granted skill has each group.
    pub(super) granted: Vec<bool>,
    main_number: u32,
    /// Index of the main group. `None` after its removal.
    main: Option<usize>,
    /// Index of the group of the Calcs tab (`calcsGroup`). `None` after its removal, or when the
    /// build has no group of its number.
    calcs: Option<usize>,
}

impl GrantedGroups {
    pub(super) fn new(doc: &BuildDocument, set_index: usize) -> Self {
        let groups = doc.skill_sets[set_index].groups.clone();
        let count = groups.len();
        // Upstream selects the main group among the saved groups, before it adds the granted
        // groups (`CalcSetup.lua:1083`).
        let last = u32::try_from(count.max(1)).unwrap_or(u32::MAX);
        let main_number = doc.meta.main_socket_group.min(last);
        let main = main_number
            .checked_sub(1)
            .and_then(|index| usize::try_from(index).ok());
        let calcs = doc
            .calcs
            .skill_number
            .checked_sub(1)
            .and_then(|index| usize::try_from(index).ok())
            .filter(|&index| index < count);
        Self {
            groups,
            original_indices: (0..count).map(Some).collect(),
            granted: vec![false; count],
            main_number,
            main,
            calcs,
        }
    }

    /// Adds an empty group at the end. Returns its index.
    pub(super) fn push_group(&mut self) -> usize {
        self.groups.push(SkillGroup {
            enabled: true,
            main_active_skill: 1,
            main_active_skill_calcs: 1,
            ..SkillGroup::default()
        });
        self.original_indices.push(None);
        self.granted.push(false);
        self.groups.len() - 1
    }

    /// Merges the granted group at `granted_index` into the plain group at `legacy_index`. The
    /// plain group becomes the main group when the granted group was the main group. Returns the
    /// index of the plain group after the merge.
    pub(super) fn merge(&mut self, granted_index: usize, legacy_index: usize) -> usize {
        let extra: Vec<_> = self.groups[granted_index]
            .gems
            .iter()
            .skip(1)
            .cloned()
            .collect();
        for gem in &extra {
            add_gem(&mut self.groups[legacy_index], gem);
        }
        self.remove(granted_index, Some(legacy_index));
        legacy_index - usize::from(granted_index < legacy_index)
    }

    /// Removes the group at `index`. Its index in the build becomes the one of the group at
    /// `merged_into`.
    fn remove(&mut self, index: usize, merged_into: Option<usize>) {
        let shifted = |other: usize| other - usize::from(other > index);
        let remap = |other: usize| {
            if other == index {
                merged_into.map(shifted)
            } else {
                Some(shifted(other))
            }
        };
        self.groups.remove(index);
        self.original_indices.remove(index);
        self.granted.remove(index);
        self.main = self.main.and_then(remap);
        self.calcs = self.calcs.and_then(remap);
    }

    /// Removes the unmarked groups that `granted_kind` accepts, then gives the main group its
    /// number. The number stays when the main group is removed, also after the removal of groups
    /// before it (`CalcSetup.lua:2132-2152`).
    pub(super) fn remove_unmarked(&mut self, granted_kind: impl Fn(&SkillGroup) -> bool) {
        for index in (0..self.groups.len()).rev() {
            if !self.granted[index] && granted_kind(&self.groups[index]) {
                self.remove(index, None);
            }
        }
        if let Some(main) = self.main {
            self.main_number = u32::try_from(main + 1).unwrap_or(1);
        }
    }

    /// `doc` with these groups in its skill set at `set_index`. `None` when no group changes. The
    /// group of the Calcs tab keeps its group, or its number when its group goes.
    pub(super) fn into_doc(self, doc: &BuildDocument, set_index: usize) -> Option<BuildDocument> {
        if self.groups == doc.skill_sets[set_index].groups {
            return None;
        }
        let mut doc = doc.clone();
        doc.skill_sets[set_index].groups = self.groups;
        doc.meta.main_socket_group = self.main_number;
        if let Some(calcs) = self.calcs.and_then(|index| u32::try_from(index + 1).ok()) {
            doc.calcs.skill_number = calcs;
        }
        Some(doc)
    }
}
