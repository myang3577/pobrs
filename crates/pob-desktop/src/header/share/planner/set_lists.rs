//! The lists that choose the tree, the skill set, and the item set of a build planner file.

use pob_session::BuildView;
use rubigo::SelectEntry;

/// The position or the ID of the set when a build has none.
const FIRST_SET: u32 = 1;

/// The sets of one kind and the chosen one.
pub(super) struct SetList {
    /// IDs and titles.
    sets: Vec<(u32, String)>,
    /// The ID of the set that the build shows.
    active: u32,
    chosen: u32,
}

impl Default for SetList {
    fn default() -> Self {
        Self::new(FIRST_SET, Vec::new())
    }
}

impl SetList {
    const fn new(active: u32, sets: Vec<(u32, String)>) -> Self {
        Self {
            sets,
            active,
            chosen: active,
        }
    }

    /// Takes the sets of the build. When they or the active one changed, the active one is chosen
    /// again. Returns whether that happened.
    pub(super) fn follow(&mut self, new: Self) -> bool {
        let is_changed = self.sets != new.sets || self.active != new.active;
        if is_changed {
            *self = new;
        }
        is_changed
    }

    pub(super) fn choose(&mut self, index: usize) {
        if let Some((id, _)) = self.sets.get(index) {
            self.chosen = *id;
        }
    }

    pub(super) const fn chosen(&self) -> u32 {
        self.chosen
    }

    pub(super) fn chosen_index(&self) -> Option<usize> {
        self.sets.iter().position(|(id, _)| *id == self.chosen)
    }

    /// Whether there is a set to choose.
    pub(super) const fn has_choice(&self) -> bool {
        self.sets.len() > 1
    }

    pub(super) fn entries(&self) -> Vec<SelectEntry> {
        self.sets
            .iter()
            .map(|(_, title)| SelectEntry::option(title.clone()))
            .collect()
    }
}

/// The trees, the skill sets, and the item sets of `build`.
pub(super) fn set_lists(build: &BuildView) -> [SetList; 3] {
    let sets = &build.sets;
    let trees = sets.tree_specs.iter().map(|set| (set.id, &set.title));
    let skills = sets.skill_sets.iter().map(|set| (set.id, &set.title));
    let items = sets.item_sets.iter().map(|set| (set.id, &set.title));
    [
        SetList::new(sets.active_spec, titled(trees)),
        SetList::new(sets.active_skill_set, titled(skills)),
        SetList::new(sets.active_item_set, titled(items)),
    ]
}

fn titled<'a>(sets: impl Iterator<Item = (u32, &'a String)>) -> Vec<(u32, String)> {
    sets.map(|(id, title)| (id, title.clone())).collect()
}
