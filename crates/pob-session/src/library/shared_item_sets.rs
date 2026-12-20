//! The item sets that all builds of a game share.

use crate::SessionError;

use std::io;
use std::path::Path;

use pob_build::{BuildError, BuildState, SharedItemSet};
use pob_core::Game;
use serde::{Deserialize, Serialize};

use super::store::SharedFiles;
use crate::settings::store::write_atomic;
use crate::views::items::item_title;
use crate::{BuildSession, BuildView, Library};

#[derive(Debug, Serialize, Deserialize)]
struct SavedItemSet {
    id: u32,
    set: SharedItemSet,
}

/// An item set saved in the shared library.
#[derive(Debug, PartialEq, Eq)]
pub struct SharedItemSetView {
    /// ID of the item set in the shared library.
    pub id: u32,
    /// Display title of the set.
    pub title: String,
    /// Display lines for the occupied slots.
    pub slots: Vec<String>,
}

/// An edit to the shared item set library.
#[derive(Debug)]
pub enum SharedItemSetEdit {
    /// Changes the title of a shared item set.
    Rename {
        /// ID of the selected entry.
        id: u32,
        /// New title of the item set.
        title: String,
    },
    /// Removes an item set from the shared library.
    Delete {
        /// ID of the selected entry.
        id: u32,
    },
    /// Changes the position of an item set in the shared library.
    Move {
        /// ID of the selected entry.
        id: u32,
        /// One-based position in the shared item sets.
        position: usize,
    },
}

fn read(path: &Path) -> Result<Vec<SavedItemSet>, BuildError> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(BuildError::Storage(error.to_string())),
    }
    .map_err(|error| BuildError::Storage(error.to_string()))
}

fn write(path: &Path, sets: &[SavedItemSet]) -> Result<(), BuildError> {
    let bytes =
        serde_json::to_vec(&sets).map_err(|error| BuildError::Storage(error.to_string()))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| BuildError::Storage(error.to_string()))?;
    }
    write_atomic(path, &bytes).map_err(|error| BuildError::Storage(error.to_string()))
}

fn position_of(sets: &[SavedItemSet], id: u32) -> Result<usize, BuildError> {
    sets.iter()
        .position(|entry| entry.id == id)
        .ok_or_else(|| BuildError::InvalidInput(format!("shared item set {id} not found")))
}

fn checked_position(position: usize, limit: usize) -> Result<usize, BuildError> {
    position
        .checked_sub(1)
        .filter(|&index| index < limit)
        .ok_or_else(|| BuildError::InvalidInput("invalid shared item set position".to_owned()))
}

fn views(sets: Vec<SavedItemSet>) -> Vec<SharedItemSetView> {
    sets.into_iter()
        .map(|entry| SharedItemSetView {
            id: entry.id,
            title: entry.set.title,
            slots: entry
                .set
                .slots
                .iter()
                .map(|(slot, item)| format!("{}: {}", slot.name, item_title(&item.text)))
                .collect(),
        })
        .collect()
}

fn edit_set(sets: &mut Vec<SavedItemSet>, edit: SharedItemSetEdit) -> Result<(), BuildError> {
    match edit {
        SharedItemSetEdit::Rename { id, title } => {
            let position = position_of(sets, id)?;
            let title = title.trim();
            if title.is_empty() {
                return Err(BuildError::InvalidInput("set title is empty".to_owned()));
            }
            title.clone_into(&mut sets[position].set.title);
        }
        SharedItemSetEdit::Delete { id } => {
            sets.remove(position_of(sets, id)?);
        }
        SharedItemSetEdit::Move { id, position } => {
            let target = checked_position(position, sets.len())?;
            let set = sets.remove(position_of(sets, id)?);
            sets.insert(target, set);
        }
    }
    Ok(())
}

/// Whether two sets have the same title and the same item texts in the same slots.
fn same_set(left: &SharedItemSet, right: &SharedItemSet) -> bool {
    left.title == right.title
        && left.slots.len() == right.slots.len()
        && left
            .slots
            .iter()
            .zip(&right.slots)
            .all(|((l_slot, l_item), (r_slot, r_item))| {
                l_slot.name == r_slot.name && l_item.text == r_item.text
            })
}

impl SharedFiles {
    /// Adds the sets of `new_sets` that the file of `game` does not have, with new IDs. Returns
    /// the count of added sets.
    pub(super) fn import_item_sets(
        &mut self,
        game: Game,
        new_sets: Vec<SharedItemSet>,
    ) -> Result<usize, BuildError> {
        let path = self.item_sets_path(game);
        let mut sets = read(&path)?;
        let high_water = self.item_set_ids.entry(game).or_default();
        let mut next_id = sets
            .iter()
            .map(|entry| entry.id)
            .fold(*high_water, u32::max);
        let count = sets.len();
        for set in new_sets {
            if sets.iter().any(|known| same_set(&known.set, &set)) {
                continue;
            }
            next_id = next_id.checked_add(1).ok_or_else(|| {
                BuildError::InvalidInput("shared item set ID overflow".to_owned())
            })?;
            sets.push(SavedItemSet { id: next_id, set });
        }
        let added = sets.len() - count;
        if added > 0 {
            write(&path, &sets)?;
            *high_water = next_id;
        }
        Ok(added)
    }
}

impl Library {
    /// Lists the shared item sets of a game.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn list_shared_item_sets(
        &self,
        game: Game,
    ) -> Result<Vec<SharedItemSetView>, SessionError> {
        let files = self.lock_shared_files();
        read(&files.item_sets_path(game))
            .map(views)
            .map_err(SessionError::from)
    }
}

impl BuildSession {
    // Keep the active build and the shared item sets file stable throughout a read-modify-write.
    fn change_shared_item_sets(
        &self,
        change: impl FnOnce(&BuildState, &mut Vec<SavedItemSet>, &mut u32) -> Result<(), BuildError>,
    ) -> Result<Vec<SharedItemSetView>, SessionError> {
        let state = self.lock()?;
        let game = state.active_build().ok_or(BuildError::NoActiveBuild)?.game;
        let mut files = self.library.lock_shared_files();
        let path = files.item_sets_path(game);
        let mut sets = read(&path)?;
        let high_water = files.item_set_ids.entry(game).or_default();
        let last_id = sets.iter().map(|entry| entry.id).max().unwrap_or(0);
        *high_water = (*high_water).max(last_id);
        let mut updated_high_water = *high_water;
        change(&state, &mut sets, &mut updated_high_water)?;
        write(&path, &sets)?;
        *high_water = updated_high_water;
        Ok(views(sets))
    }

    /// Adds a copy of a build item set to the shared library.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn share_item_set(
        &self,
        id: u32,
        position: usize,
    ) -> Result<Vec<SharedItemSetView>, SessionError> {
        self.change_shared_item_sets(|state, sets, high_water| {
            let target = checked_position(position, sets.len() + 1)?;
            let set = state.snapshot_item_set(id)?;
            let id = high_water.checked_add(1).ok_or_else(|| {
                BuildError::InvalidInput("shared item set ID overflow".to_owned())
            })?;
            sets.insert(target, SavedItemSet { id, set });
            *high_water = id;
            Ok(())
        })
    }

    /// Copies a shared item set into the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn add_shared_item_set(&self, id: u32, position: usize) -> Result<BuildView, SessionError> {
        self.edit(|state| {
            let game = state.active_build().ok_or(BuildError::NoActiveBuild)?.game;
            let mut sets = {
                let files = self.library.lock_shared_files();
                read(&files.item_sets_path(game))?
            };
            let snapshot = sets.remove(position_of(&sets, id)?).set;
            let index = position
                .checked_sub(1)
                .ok_or_else(|| BuildError::InvalidInput("invalid item set position".to_owned()))?;
            state.insert_shared_item_set(snapshot, index)
        })
    }
}

#[cfg(test)]
mod tests;

impl BuildSession {
    /// Renames, moves, or removes a shared item set.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn edit_shared_item_set(
        &self,
        edit: SharedItemSetEdit,
    ) -> Result<Vec<SharedItemSetView>, SessionError> {
        self.change_shared_item_sets(|_, sets, _| edit_set(sets, edit))
    }
}
