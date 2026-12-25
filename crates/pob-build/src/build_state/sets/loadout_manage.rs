//! Creating, renaming, copying, customizing, deleting, and reordering loadouts
//! (upstream `Build.lua` and `BuildSetListControl.lua`).

use pob_core::build_xml::BuildDocument;

use super::named_loadouts::{NamedLoadout, named_loadouts, spec_title};
use super::{
    create_id_set, delete_id_set, delete_tree_spec, duplicate_id_set, new_tree_spec, rename_id_set,
    require_id, spec_class_names, spec_pos, sync_active_spec_names,
};
use crate::build_state::edit::{not_found, trim_non_empty};
use crate::evaluate::count_nodes;
use crate::{BuildError, BuildState, BuildSummary, GameData};

/// One loadout management edit in the Manage Loadouts popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadoutEdit {
    /// Creates a new tree spec, item set, skill set, and config set with `name` and activates them.
    New {
        /// Name of the new loadout.
        name: String,
    },
    /// Renames the tree spec and sets of an existing loadout.
    Rename {
        /// Current name of the loadout.
        loadout_name: String,
        /// Replacement name.
        new_name: String,
    },
    /// Deep-copies the tree spec and sets of an existing loadout with `new_name` and activates
    /// them.
    Copy {
        /// Name of the loadout to copy.
        source_name: String,
        /// Name of the new loadout.
        new_name: String,
    },
    /// Creates a custom loadout by copying each chosen set (`Some(id)`) or creating a blank one
    /// (`None`), then activates all four sets.
    Custom {
        /// Name of the new loadout.
        name: String,
        /// 1-based tree spec position to copy, or `None` for a blank spec.
        tree_spec: Option<u32>,
        /// Item set ID to copy, or `None` for a blank item set.
        item_set: Option<u32>,
        /// Skill set ID to copy, or `None` for a blank skill set.
        skill_set: Option<u32>,
        /// Config set ID to copy, or `None` for a blank config set.
        config_set: Option<u32>,
    },
    /// Deletes a loadout's tree spec and sets (keeping at least one set of each kind) and switches
    /// to an adjacent loadout.
    Delete {
        /// Name of the loadout to delete.
        loadout_name: String,
    },
    /// Reorders the exact-match loadouts list from 1-based position `from` to `to`.
    Reorder {
        /// 1-based source position in the exact-match loadouts list.
        from: u32,
        /// 1-based destination position in the exact-match loadouts list.
        to: u32,
    },
}

/// Validates that `name` is non-blank and does not collide with an existing tree spec title.
fn validate_new_name(doc: &BuildDocument, name: &str) -> Result<String, BuildError> {
    let trimmed = trim_non_empty(Some(name.to_owned()))
        .ok_or_else(|| BuildError::InvalidInput("loadout name is empty".to_owned()))?;
    let exists = (0..doc.specs.len()).any(|index| {
        let plain = doc.specs[index].title.as_deref().unwrap_or("Default");
        plain == trimmed || spec_title(doc, index) == trimmed
    });
    if exists {
        return Err(BuildError::InvalidInput(format!(
            "loadout '{trimmed}' already exists"
        )));
    }
    Ok(trimmed)
}

/// Exact-match (untagged) loadouts managed in the Manage Loadouts popup.
fn manageable_loadouts(doc: &BuildDocument) -> Vec<NamedLoadout> {
    named_loadouts(doc)
        .into_iter()
        .filter(|loadout| !loadout.tagged)
        .collect()
}

fn find_manageable(doc: &BuildDocument, name: &str) -> Result<NamedLoadout, BuildError> {
    manageable_loadouts(doc)
        .into_iter()
        .find(|loadout| loadout.name == name)
        .ok_or_else(|| not_found(format!("loadout '{name}'")))
}

const fn is_active_loadout(doc: &BuildDocument, loadout: &NamedLoadout) -> bool {
    doc.active_spec == loadout.tree_spec
        && doc.active_item_set == loadout.item_set
        && doc.active_skill_set == loadout.skill_set
        && doc.active_config_set == loadout.config_set
}

fn next_spec_id(specs_len: usize) -> Result<u32, BuildError> {
    u32::try_from(specs_len)
        .map_err(|_| BuildError::InvalidInput("tree spec ID overflow".to_owned()))
}

fn create_or_copy_custom(
    state: &mut BuildState,
    name: String,
    tree_spec: Option<u32>,
    item_set: Option<u32>,
    skill_set: Option<u32>,
    config_set: Option<u32>,
) -> Result<(), BuildError> {
    let doc = state.open.doc()?;
    let spec = match tree_spec {
        None => new_tree_spec(doc, state.game_data(doc.game), Some(name.clone())),
        Some(id) => {
            let mut cloned = doc.specs[spec_pos(&doc.specs, id)?].clone();
            cloned.title = Some(name.clone());
            cloned
        }
    };
    let (doc, _) = state.open.build.as_mut().ok_or(BuildError::NoActiveBuild)?;
    doc.specs.push(spec);
    doc.active_spec = next_spec_id(doc.specs.len())?;
    match item_set {
        None => create_id_set(
            &mut doc.item_sets,
            &mut doc.active_item_set,
            Some(name.clone()),
            true,
        )?,
        Some(id) => duplicate_id_set(
            &mut doc.item_sets,
            &mut doc.active_item_set,
            id,
            Some(name.clone()),
            true,
        )?,
    };
    match skill_set {
        None => create_id_set(
            &mut doc.skill_sets,
            &mut doc.active_skill_set,
            Some(name.clone()),
            true,
        )?,
        Some(id) => duplicate_id_set(
            &mut doc.skill_sets,
            &mut doc.active_skill_set,
            id,
            Some(name.clone()),
            true,
        )?,
    };
    match config_set {
        None => create_id_set(
            &mut doc.config_sets,
            &mut doc.active_config_set,
            Some(name),
            true,
        )?,
        Some(id) => duplicate_id_set(
            &mut doc.config_sets,
            &mut doc.active_config_set,
            id,
            Some(name),
            true,
        )?,
    };
    sync_active_spec_names(state)
}

fn next_loadout_after_delete(
    doc: &BuildDocument,
    list: &[NamedLoadout],
    pos: usize,
    target: &NamedLoadout,
) -> NamedLoadout {
    // Resolve the next loadout before removing a spec shifts tree spec indices, including linked
    // loadouts that appear in the dropdown but not in Manage Loadouts.
    let mut next = if is_active_loadout(doc, target) {
        let next_index = if pos > 0 { pos - 1 } else { pos + 1 };
        list[next_index].clone()
    } else if let Some(active) = named_loadouts(doc)
        .into_iter()
        .find(|loadout| is_active_loadout(doc, loadout))
    {
        active
    } else {
        list[usize::from(pos == 0)].clone()
    };
    if next.tree_spec > target.tree_spec {
        next.tree_spec -= 1;
    }
    next
}

fn activate_existing_loadout(doc: &mut BuildDocument, next: &NamedLoadout) {
    if spec_pos(&doc.specs, next.tree_spec).is_ok() {
        doc.active_spec = next.tree_spec;
    }
    if doc.item_sets.iter().any(|set| set.id == next.item_set) {
        doc.active_item_set = next.item_set;
    }
    if doc.skill_sets.iter().any(|set| set.id == next.skill_set) {
        doc.active_skill_set = next.skill_set;
    }
    if doc.config_sets.iter().any(|set| set.id == next.config_set) {
        doc.active_config_set = next.config_set;
    }
}

fn delete_loadout_inner(state: &mut BuildState, loadout_name: &str) -> Result<(), BuildError> {
    let doc = state.active_build_ref()?;
    let list = manageable_loadouts(doc);
    let pos = list
        .iter()
        .position(|loadout| loadout.name == loadout_name)
        .ok_or_else(|| not_found(format!("loadout '{loadout_name}'")))?;
    if list.len() <= 1 {
        return Err(BuildError::InvalidInput(
            "cannot delete the last loadout".to_owned(),
        ));
    }
    let target = list[pos].clone();
    let next = next_loadout_after_delete(doc, &list, pos, &target);

    state.recorded(|state| {
        let (doc, _) = state.open.build.as_mut().ok_or(BuildError::NoActiveBuild)?;
        delete_tree_spec(doc, target.tree_spec)?;
        if doc.item_sets.len() > 1 {
            delete_id_set(
                &mut doc.item_sets,
                &mut doc.active_item_set,
                target.item_set,
            )?;
        }
        if doc.skill_sets.len() > 1 {
            delete_id_set(
                &mut doc.skill_sets,
                &mut doc.active_skill_set,
                target.skill_set,
            )?;
        }
        if doc.config_sets.len() > 1 {
            delete_id_set(
                &mut doc.config_sets,
                &mut doc.active_config_set,
                target.config_set,
            )?;
        }
        activate_existing_loadout(doc, &next);
        sync_active_spec_names(state)
    })
}

fn reorder_loadout_inner(state: &mut BuildState, from: u32, to: u32) -> Result<(), BuildError> {
    let doc = state.active_build_ref()?;
    let list = manageable_loadouts(doc);
    let len = list.len();
    let from_idx = usize::try_from(from)
        .ok()
        .and_then(|value| value.checked_sub(1))
        .filter(|&index| index < len)
        .ok_or_else(|| not_found(format!("loadout at position {from}")))?;
    let to_idx = usize::try_from(to)
        .ok()
        .and_then(|value| value.checked_sub(1))
        .filter(|&index| index < len)
        .ok_or_else(|| not_found(format!("loadout at position {to}")))?;
    if from_idx == to_idx {
        return Ok(());
    }
    let slots: Vec<usize> = list
        .iter()
        .map(|loadout| spec_pos(&doc.specs, loadout.tree_spec))
        .collect::<Result<_, _>>()?;
    // A spec in two slots would leave another spec out of the new order.
    let mut unique_slots = slots.clone();
    unique_slots.sort_unstable();
    unique_slots.dedup();
    if unique_slots.len() != len {
        return Err(BuildError::InvalidInput(
            "two loadouts share a tree spec".to_owned(),
        ));
    }
    let mut moved_slots = slots.clone();
    let moved = moved_slots.remove(from_idx);
    moved_slots.insert(to_idx, moved);

    state.recorded(|state| {
        let (doc, summary) = state.open.build.as_mut().ok_or(BuildError::NoActiveBuild)?;
        let active_idx = spec_pos(&doc.specs, doc.active_spec).ok();
        let old_specs = std::mem::take(&mut doc.specs);
        let mut mapping: Vec<usize> = (0..old_specs.len()).collect();
        for (&dest_slot, &src_slot) in slots.iter().zip(&moved_slots) {
            mapping[dest_slot] = src_slot;
        }
        let mut by_slot: Vec<Option<_>> = old_specs.into_iter().map(Some).collect();
        doc.specs = mapping
            .iter()
            .filter_map(|&src| by_slot[src].take())
            .collect();
        if let Some(active) = active_idx
            && let Some(new_pos) = mapping.iter().position(|&src| src == active)
        {
            doc.active_spec = next_spec_id(new_pos + 1)?;
        }
        *summary = BuildSummary::from_document(doc);
        Ok(())
    })
}

/// Class (or ascendancy) label and allocated passive point count of a tree spec, as shown in the
/// Manage Loadouts popup (`BuildSetListControl:GetRowValue`).
#[must_use]
pub fn loadout_spec_info(
    doc: &BuildDocument,
    game_data: Option<&GameData>,
    spec_index: u32,
) -> (String, usize) {
    let Some(spec) = spec_pos(&doc.specs, spec_index)
        .ok()
        .and_then(|pos| doc.specs.get(pos))
    else {
        return (String::new(), 0);
    };
    let tree = game_data.and_then(|game| game.tree_for_version(spec.tree_version.as_deref()).ok());
    let class_label = tree
        .and_then(|tree| spec_class_names(tree, spec))
        .map_or_else(
            || {
                doc.meta
                    .ascend_class_name
                    .clone()
                    .or_else(|| doc.meta.class_name.clone())
                    .unwrap_or_default()
            },
            |(class_name, ascendancy)| ascendancy.unwrap_or(class_name),
        );
    let points_used = count_nodes(spec, tree).0.points;
    (class_label, points_used)
}

impl BuildState {
    /// Applies one loadout management edit in a single undoable step.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, a name is blank or already exists, a referenced
    /// loadout or set does not exist, or the edit would delete the last loadout.
    pub fn edit_loadout(&mut self, edit: LoadoutEdit) -> Result<(), BuildError> {
        match edit {
            LoadoutEdit::New { name } => {
                let name = validate_new_name(self.active_build_ref()?, &name)?;
                self.recorded(|state| create_or_copy_custom(state, name, None, None, None, None))
            }
            LoadoutEdit::Rename {
                loadout_name,
                new_name,
            } => {
                let doc = self.active_build_ref()?;
                let target = find_manageable(doc, &loadout_name)?;
                let new_name = validate_new_name(doc, &new_name)?;
                self.edit_document(|doc| {
                    let pos = spec_pos(&doc.specs, target.tree_spec)?;
                    doc.specs[pos].title = Some(new_name.clone());
                    rename_id_set(&mut doc.item_sets, target.item_set, new_name.clone())?;
                    rename_id_set(&mut doc.skill_sets, target.skill_set, new_name.clone())?;
                    rename_id_set(&mut doc.config_sets, target.config_set, new_name)?;
                    Ok(())
                })
            }
            LoadoutEdit::Copy {
                source_name,
                new_name,
            } => {
                let doc = self.active_build_ref()?;
                let source = find_manageable(doc, &source_name)?;
                let new_name = validate_new_name(doc, &new_name)?;
                self.recorded(|state| {
                    create_or_copy_custom(
                        state,
                        new_name,
                        Some(source.tree_spec),
                        Some(source.item_set),
                        Some(source.skill_set),
                        Some(source.config_set),
                    )
                })
            }
            LoadoutEdit::Custom {
                name,
                tree_spec,
                item_set,
                skill_set,
                config_set,
            } => {
                let doc = self.active_build_ref()?;
                let name = validate_new_name(doc, &name)?;
                if let Some(id) = tree_spec {
                    spec_pos(&doc.specs, id)?;
                }
                if let Some(id) = item_set {
                    require_id("item set", &doc.item_sets, id, |set| set.id)?;
                }
                if let Some(id) = skill_set {
                    require_id("skill set", &doc.skill_sets, id, |set| set.id)?;
                }
                if let Some(id) = config_set {
                    require_id("config set", &doc.config_sets, id, |set| set.id)?;
                }
                self.recorded(|state| {
                    create_or_copy_custom(state, name, tree_spec, item_set, skill_set, config_set)
                })
            }
            LoadoutEdit::Delete { loadout_name } => delete_loadout_inner(self, &loadout_name),
            LoadoutEdit::Reorder { from, to } => reorder_loadout_inner(self, from, to),
        }
    }
}
