//! Switching and CRUD management of tree specs, item sets, skill sets, config sets, and weapon
//! swap.

use pob_core::build_xml::{BuildDocument, ConfigSet, ItemSet, SkillSet, TreeSpec, Unmodelled};
use pob_data_gen::tree::PassiveTreeData;
use serde::{Deserialize, Serialize};

use super::AppState;
use super::edit::{not_found, trim_non_empty};
use super::items::active_item_set_mut;
use super::passive::{spec_class, start_nodes};
use crate::evaluate::active_spec;
use crate::{AppError, BuildSummary, GameBundle};

mod compare;
mod loadout;
#[cfg(test)]
mod loadout_tests;
mod named_loadouts;
mod spec_rows;
#[cfg(test)]
mod spec_rows_tests;
#[cfg(test)]
mod tests;

pub(super) use compare::ComparedBuilds;
pub use compare::{
    ComparePowerCategories, ComparePowerCategory, ComparePowerReport, ComparePowerRow,
    ComparePowerSnapshot, ComparedBuildList, ComparedItemPlace,
};
pub use loadout::LoadoutSelection;
pub use named_loadouts::{NamedLoadout, named_loadouts};
pub use spec_rows::{SpecRefund, SpecSwitch, TreeSpecRow, TreeSpecTooltip};

/// Which set collection of a build a set-management operation targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetKind {
    /// Passive tree specs (`<Spec>`).
    TreeSpec,
    /// Item sets (`<ItemSet>`).
    ItemSet,
    /// Skill sets (`<SkillSet>`).
    SkillSet,
    /// Config sets (`<ConfigSet>`).
    ConfigSet,
}

trait NamedSet: Clone {
    const KIND_LABEL: &'static str;

    fn id(&self) -> u32;
    fn set_id(&mut self, id: u32);
    fn title(&self) -> Option<&str>;
    fn set_title(&mut self, title: Option<String>);
    fn empty(id: u32, title: Option<String>) -> Self;
}

macro_rules! impl_named_set {
    ($ty:ty, $label:literal, $empty:expr) => {
        impl NamedSet for $ty {
            const KIND_LABEL: &'static str = $label;

            fn id(&self) -> u32 {
                self.id
            }

            fn set_id(&mut self, id: u32) {
                self.id = id;
            }

            fn title(&self) -> Option<&str> {
                self.title.as_deref()
            }

            fn set_title(&mut self, title: Option<String>) {
                self.title = title;
            }

            fn empty(id: u32, title: Option<String>) -> Self {
                ($empty)(id, title)
            }
        }
    };
}

impl_named_set!(ItemSet, "item set", |id, title| Self {
    id,
    title,
    use_second_weapon_set: false,
    slots: Vec::new(),
    character_runes: Vec::new(),
    unmodelled: Unmodelled::default(),
});

impl_named_set!(SkillSet, "skill set", |id, title| Self {
    id,
    title,
    groups: Vec::new(),
    unmodelled: Unmodelled::default(),
});

impl_named_set!(ConfigSet, "config set", |id, title| Self {
    id,
    title,
    inputs: Vec::new(),
    placeholders: Vec::new(),
    custom_modifier_blocks: Vec::new(),
    unmodelled: Unmodelled::default(),
});

/// Checks that a set with this ID exists.
fn require_id<T>(
    kind: &str,
    sets: &[T],
    id: u32,
    id_of: impl Fn(&T) -> u32,
) -> Result<(), AppError> {
    if sets.iter().any(|set| id_of(set) == id) {
        Ok(())
    } else {
        Err(not_found(format!("{kind} {id}")))
    }
}

/// Resolves the displayed title of a set or tree spec.
#[must_use]
pub fn set_display_title(title: Option<&str>, id: u32, prefix: &str) -> String {
    match title.map(str::trim).filter(|t| !t.is_empty()) {
        Some(trimmed) => trimmed.to_owned(),
        None if id == 1 => "Default".to_owned(),
        None => format!("{prefix} {id}"),
    }
}

/// Computes the title of a duplicated set from an optional custom title or `"<Title> (Copy)"`.
fn copy_title(existing: Option<&str>, id: u32, prefix: &str, custom: Option<String>) -> String {
    trim_non_empty(custom)
        .unwrap_or_else(|| format!("{} (Copy)", set_display_title(existing, id, prefix)))
}

pub(super) fn require_title(title: String) -> Result<String, AppError> {
    trim_non_empty(Some(title))
        .ok_or_else(|| AppError::InvalidInput("set title is empty".to_owned()))
}

fn next_set_id<T: NamedSet>(sets: &[T]) -> Result<u32, AppError> {
    sets.iter()
        .map(NamedSet::id)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| AppError::InvalidInput("set ID overflow".to_owned()))
}

fn create_id_set<T: NamedSet>(
    sets: &mut Vec<T>,
    active: &mut u32,
    title: Option<String>,
    activate: bool,
) -> Result<u32, AppError> {
    let id = next_set_id(sets)?;
    sets.push(T::empty(id, trim_non_empty(title)));
    if activate {
        *active = id;
    }
    Ok(id)
}

fn duplicate_id_set<T: NamedSet>(
    sets: &mut Vec<T>,
    active: &mut u32,
    set_id: u32,
    title: Option<String>,
    activate: bool,
) -> Result<u32, AppError> {
    let existing = sets
        .iter()
        .find(|set| set.id() == set_id)
        .ok_or_else(|| not_found(format!("{} {set_id}", T::KIND_LABEL)))?;
    let next_id = next_set_id(sets)?;
    let next_title = copy_title(existing.title(), set_id, "Set", title);
    let mut cloned = existing.clone();
    cloned.set_id(next_id);
    cloned.set_title(Some(next_title));
    sets.push(cloned);
    if activate {
        *active = next_id;
    }
    Ok(next_id)
}

fn rename_id_set<T: NamedSet>(sets: &mut [T], set_id: u32, title: String) -> Result<(), AppError> {
    let trimmed = require_title(title)?;
    let set = sets
        .iter_mut()
        .find(|set| set.id() == set_id)
        .ok_or_else(|| not_found(format!("{} {set_id}", T::KIND_LABEL)))?;
    set.set_title(Some(trimmed));
    Ok(())
}

fn delete_id_set<T: NamedSet>(
    sets: &mut Vec<T>,
    active: &mut u32,
    set_id: u32,
) -> Result<(), AppError> {
    let pos = sets
        .iter()
        .position(|set| set.id() == set_id)
        .ok_or_else(|| not_found(format!("{} {set_id}", T::KIND_LABEL)))?;
    if sets.len() <= 1 {
        return Err(AppError::InvalidInput(format!(
            "cannot delete the last {}",
            T::KIND_LABEL
        )));
    }
    sets.remove(pos);
    if *active == set_id {
        *active = sets[pos.saturating_sub(1)].id();
    } else if !sets.iter().any(|set| set.id() == *active) {
        *active = sets[0].id();
    }
    Ok(())
}

fn spec_pos(specs: &[TreeSpec], spec_index: u32) -> Result<usize, AppError> {
    usize::try_from(spec_index)
        .ok()
        .and_then(|index| index.checked_sub(1))
        .filter(|&index| index < specs.len())
        .ok_or_else(|| not_found(format!("tree spec {spec_index}")))
}

fn new_tree_spec(
    doc: &BuildDocument,
    bundle: Option<&GameBundle>,
    title: Option<String>,
) -> TreeSpec {
    let current = active_spec(doc);
    let tree_version = bundle
        .map(|b| b.tree.tree_version.clone())
        .or_else(|| current.and_then(|spec| spec.tree_version.clone()));
    let class_id = current.and_then(|spec| {
        let tree = bundle.and_then(|b| b.tree_for_version(spec.tree_version.as_deref()).ok());
        let class = tree.and_then(|tree| spec_class(tree, spec));
        class.map(|class| class.id).or(spec.class_id)
    });
    let ascend_class_id = current.and_then(|spec| spec.ascend_class_id);
    let mut spec = TreeSpec {
        title: trim_non_empty(title),
        tree_version,
        class_id,
        ascend_class_id,
        secondary_ascend_class_id: current.map_or(0, |spec| spec.secondary_ascend_class_id),
        class_internal_id: current.and_then(|spec| spec.class_internal_id),
        ascendancy_internal_id: current.and_then(|spec| spec.ascendancy_internal_id.clone()),
        ..TreeSpec::default()
    };
    if let Some(bundle) = bundle {
        spec.nodes = start_nodes(&bundle.tree, &spec);
    }
    spec
}

pub(super) fn push_tree_spec(
    state: &mut AppState,
    spec: TreeSpec,
    activate: bool,
) -> Result<u32, AppError> {
    let (doc, summary) = state.build.as_mut().ok_or(AppError::NoActiveBuild)?;
    doc.specs.push(spec);
    let id = u32::try_from(doc.specs.len())
        .map_err(|_| AppError::InvalidInput("tree spec ID overflow".to_owned()))?;
    if activate {
        doc.active_spec = id;
        sync_active_spec_names(state)?;
    } else {
        *summary = BuildSummary::from_document(doc);
    }
    Ok(id)
}

fn delete_tree_spec(doc: &mut BuildDocument, spec_index: u32) -> Result<bool, AppError> {
    let pos = spec_pos(&doc.specs, spec_index)?;
    if doc.specs.len() <= 1 {
        return Err(AppError::InvalidInput(
            "cannot delete the last tree spec".to_owned(),
        ));
    }
    doc.specs.remove(pos);
    if doc.active_spec == spec_index {
        doc.active_spec = spec_index.saturating_sub(1).max(1);
        return Ok(true);
    }
    if doc.active_spec > spec_index {
        doc.active_spec -= 1;
        return Ok(false);
    }
    let out_of_bounds = usize::try_from(doc.active_spec)
        .ok()
        .is_none_or(|active| active == 0 || active > doc.specs.len());
    if out_of_bounds {
        doc.active_spec = 1;
        return Ok(true);
    }
    Ok(false)
}

/// The class name and ascendancy name of a spec. `None` when the spec has no class ID or the tree
/// does not know it. The ascendancy ID is the 1-based position in the class, 0 for none.
fn spec_class_names(tree: &PassiveTreeData, spec: &TreeSpec) -> Option<(String, Option<String>)> {
    let class = spec_class(tree, spec)?;
    let ascendancy = spec
        .ascend_class_id
        .and_then(|id| {
            class
                .ascendancies
                .get(usize::try_from(id).ok()?.checked_sub(1)?)
        })
        .map(|ascendancy| ascendancy.name.clone());
    Some((class.name.clone(), ascendancy))
}

fn sync_active_spec_names(state: &mut AppState) -> Result<(), AppError> {
    let doc = &state.build.as_ref().ok_or(AppError::NoActiveBuild)?.0;
    let names = match (active_spec(doc), state.active_tree()?) {
        (Some(spec), Some(tree)) => spec_class_names(tree, spec),
        _ => None,
    };
    let (doc, summary) = state.build.as_mut().ok_or(AppError::NoActiveBuild)?;
    if let Some((class_name, ascend_class_name)) = names {
        doc.meta.class_name = Some(class_name);
        doc.meta.ascend_class_name = ascend_class_name;
    }
    *summary = BuildSummary::from_document(doc);
    Ok(())
}

impl AppState {
    /// Runs an undoable edit of the active build and refreshes its summary.
    fn edit_document<T>(
        &mut self,
        edit: impl FnOnce(&mut BuildDocument) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        self.recorded(|state| {
            let (doc, summary) = state.build.as_mut().ok_or(AppError::NoActiveBuild)?;
            let out = edit(doc)?;
            *summary = BuildSummary::from_document(doc);
            Ok(out)
        })
    }

    /// Selects the active passive tree spec by its 1-based position. The class and ascendancy of
    /// the build follow the spec when the game data is loaded.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the position is out of range, or the tree version
    /// of the spec is not loaded. The build stays unchanged.
    pub fn set_active_spec(&mut self, spec_index: u32) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = &mut state.build.as_mut().ok_or(AppError::NoActiveBuild)?.0;
            spec_pos(&doc.specs, spec_index)?;
            doc.active_spec = spec_index;
            sync_active_spec_names(state)
        })
    }

    /// Selects the active item set by ID.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or no item set has the ID.
    pub fn set_active_item_set(&mut self, set_id: u32) -> Result<(), AppError> {
        self.edit_document(|doc| {
            require_id("item set", &doc.item_sets, set_id, |set| set.id)?;
            doc.active_item_set = set_id;
            Ok(())
        })
    }

    /// Selects the first or second weapon set of the active item set.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the build has no item set.
    pub fn set_weapon_swap(&mut self, use_second_weapon_set: bool) -> Result<(), AppError> {
        self.edit_document(|doc| {
            let set = active_item_set_mut(doc).ok_or_else(|| not_found("item set"))?;
            set.use_second_weapon_set = use_second_weapon_set;
            Ok(())
        })
    }

    /// Selects the active skill set by ID.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or no skill set has the ID.
    pub fn set_active_skill_set(&mut self, set_id: u32) -> Result<(), AppError> {
        self.edit_document(|doc| {
            require_id("skill set", &doc.skill_sets, set_id, |set| set.id)?;
            doc.active_skill_set = set_id;
            Ok(())
        })
    }

    /// Selects the active config set by ID.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or no config set has the ID.
    pub fn set_active_config_set(&mut self, set_id: u32) -> Result<(), AppError> {
        self.edit_document(|doc| {
            require_id("config set", &doc.config_sets, set_id, |set| set.id)?;
            doc.active_config_set = set_id;
            Ok(())
        })
    }

    /// Inserts a new or duplicated set entry, optionally switching active to it.
    fn add_set_entry(
        &mut self,
        kind: SetKind,
        source_id: Option<u32>,
        title: Option<String>,
        activate: bool,
    ) -> Result<u32, AppError> {
        if kind == SetKind::TreeSpec {
            return self.recorded(|state| {
                let doc = &state.build.as_ref().ok_or(AppError::NoActiveBuild)?.0;
                let spec = match source_id {
                    None => new_tree_spec(doc, state.bundle(doc.game), title),
                    Some(id) => {
                        let mut cloned = doc.specs[spec_pos(&doc.specs, id)?].clone();
                        cloned.title = Some(copy_title(cloned.title.as_deref(), id, "Tree", title));
                        cloned
                    }
                };
                push_tree_spec(state, spec, activate)
            });
        }
        self.edit_document(|doc| match (kind, source_id) {
            (SetKind::ItemSet, None) => create_id_set(
                &mut doc.item_sets,
                &mut doc.active_item_set,
                title,
                activate,
            ),
            (SetKind::SkillSet, None) => create_id_set(
                &mut doc.skill_sets,
                &mut doc.active_skill_set,
                title,
                activate,
            ),
            (SetKind::ConfigSet, None) => create_id_set(
                &mut doc.config_sets,
                &mut doc.active_config_set,
                title,
                activate,
            ),
            (SetKind::ItemSet, Some(id)) => duplicate_id_set(
                &mut doc.item_sets,
                &mut doc.active_item_set,
                id,
                title,
                activate,
            ),
            (SetKind::SkillSet, Some(id)) => duplicate_id_set(
                &mut doc.skill_sets,
                &mut doc.active_skill_set,
                id,
                title,
                activate,
            ),
            (SetKind::ConfigSet, Some(id)) => duplicate_id_set(
                &mut doc.config_sets,
                &mut doc.active_config_set,
                id,
                title,
                activate,
            ),
            (SetKind::TreeSpec, _) => {
                Err(AppError::InvalidInput("unexpected tree spec".to_owned()))
            }
        })
    }

    /// Creates a new set or tree spec, optionally switching active to it, and returns its ID.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the set ID overflows.
    pub fn create_set(
        &mut self,
        kind: SetKind,
        title: Option<String>,
        activate: bool,
    ) -> Result<u32, AppError> {
        self.add_set_entry(kind, None, title, activate)
    }

    /// Deep-clones an existing set or tree spec with `"<Title> (Copy)"` or a user title,
    /// optionally switching active to it, and returns the new ID.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the source set does not exist, or the ID
    /// overflows.
    pub fn duplicate_set(
        &mut self,
        kind: SetKind,
        set_id: u32,
        title: Option<String>,
        activate: bool,
    ) -> Result<u32, AppError> {
        self.add_set_entry(kind, Some(set_id), title, activate)
    }

    /// Renames a set or tree spec.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, `title` is blank, or the set does not exist.
    pub fn rename_set(
        &mut self,
        kind: SetKind,
        set_id: u32,
        title: String,
    ) -> Result<(), AppError> {
        self.edit_document(|doc| match kind {
            SetKind::TreeSpec => {
                let trimmed = require_title(title)?;
                let pos = spec_pos(&doc.specs, set_id)?;
                doc.specs[pos].title = Some(trimmed);
                Ok(())
            }
            SetKind::ItemSet => rename_id_set(&mut doc.item_sets, set_id, title),
            SetKind::SkillSet => rename_id_set(&mut doc.skill_sets, set_id, title),
            SetKind::ConfigSet => rename_id_set(&mut doc.config_sets, set_id, title),
        })
    }

    /// Moves the tree spec at the 1-based position `from` to the position `to`. The active spec
    /// stays active.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or a position is out of range.
    pub fn move_tree_spec(&mut self, from: u32, to: u32) -> Result<(), AppError> {
        self.edit_document(|doc| {
            let source = spec_pos(&doc.specs, from)?;
            let target = spec_pos(&doc.specs, to)?;
            let spec = doc.specs.remove(source);
            doc.specs.insert(target, spec);
            let active = doc.active_spec;
            doc.active_spec = if active == from {
                to
            } else if from < active && active <= to {
                active - 1
            } else if to <= active && active < from {
                active + 1
            } else {
                active
            };
            Ok(())
        })
    }

    /// Deletes a set or tree spec. Rejects deleting the last remaining entry. When deleting the
    /// active entry, activates the previous remaining entry (or the first when deleting index 0).
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the set does not exist, or it is the last entry.
    pub fn delete_set(&mut self, kind: SetKind, set_id: u32) -> Result<(), AppError> {
        match kind {
            SetKind::TreeSpec => self.recorded(|state| {
                let (doc, summary) = state.build.as_mut().ok_or(AppError::NoActiveBuild)?;
                let active_changed = delete_tree_spec(doc, set_id)?;
                if active_changed {
                    sync_active_spec_names(state)?;
                } else {
                    *summary = BuildSummary::from_document(doc);
                }
                Ok(())
            }),
            SetKind::ItemSet => self.edit_document(|doc| {
                delete_id_set(&mut doc.item_sets, &mut doc.active_item_set, set_id)
            }),
            SetKind::SkillSet => self.edit_document(|doc| {
                delete_id_set(&mut doc.skill_sets, &mut doc.active_skill_set, set_id)
            }),
            SetKind::ConfigSet => self.edit_document(|doc| {
                delete_id_set(&mut doc.config_sets, &mut doc.active_config_set, set_id)
            }),
        }
    }
}
