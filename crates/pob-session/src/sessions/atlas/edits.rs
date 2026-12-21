//! Undoable editing operations on [`AtlasSession`].

use pob_build::atlas::planner;
use pob_build::atlas::{AtlasError, AtlasLoadout, AtlasTree, AtlasVariant, MAX_LOADOUTS};
use pob_core::Game;
use pob_data_gen::tree::AtlasTreeData;

use super::AtlasSession;
use crate::SessionError;

fn ensure_loadout_index(doc: &AtlasTree, index: usize) -> Result<(), AtlasError> {
    if index >= doc.loadouts.len() {
        return Err(AtlasError::LoadoutOutOfBounds {
            index,
            count: doc.loadouts.len(),
        });
    }
    Ok(())
}

fn active_loadout_mut(doc: &mut AtlasTree) -> Result<&mut AtlasLoadout, AtlasError> {
    let index = doc.active_loadout;
    let count = doc.loadouts.len();
    doc.active_mut()
        .ok_or(AtlasError::InvalidActiveLoadout { index, count })
}

fn next_default_loadout_name(loadouts: &[AtlasLoadout]) -> String {
    for n in 1..=MAX_LOADOUTS {
        let candidate = format!("Loadout {n}");
        if loadouts.iter().all(|loadout| loadout.name != candidate) {
            return candidate;
        }
    }
    format!("Loadout {}", loadouts.len() + 1)
}

impl AtlasSession {
    /// Runs an edit over the active [`AtlasTree`] and records an undo snapshot if it succeeds and
    /// changes the document.
    fn edit_doc<T>(
        &self,
        edit: impl FnOnce(&mut AtlasTree) -> Result<T, SessionError>,
    ) -> Result<T, SessionError> {
        let mut state = self.lock();
        let before = state.doc.clone();
        match edit(&mut state.doc) {
            Ok(value) => {
                state.commit_change(before);
                Ok(value)
            }
            Err(err) => {
                state.doc = before;
                Err(err)
            }
        }
    }

    /// Runs an edit requiring the active [`AtlasTreeData`] and records an undo snapshot on change.
    fn edit_with_data<T>(
        &self,
        edit: impl FnOnce(&AtlasTreeData, &mut AtlasTree) -> Result<T, SessionError>,
    ) -> Result<T, SessionError> {
        let mut state = self.lock();
        let game_data = self.game_data.for_game(state.doc.game)?;
        let data = game_data.atlas_tree(Some(&state.doc.tree_version), state.doc.variant.into())?;
        let before = state.doc.clone();
        match edit(data, &mut state.doc) {
            Ok(value) => {
                state.commit_change(before);
                Ok(value)
            }
            Err(err) => {
                state.doc = before;
                Err(err)
            }
        }
    }

    /// Allocates the shortest path to `node_id` in the active loadout, returning newly allocated
    /// node IDs in path order.
    ///
    /// # Errors
    ///
    /// Returns an error if `PoE 1` game data is not loaded or the target cannot be allocated.
    pub fn allocate(&self, node_id: u32) -> Result<Vec<u32>, SessionError> {
        self.edit_with_data(|data, doc| {
            let loadout = active_loadout_mut(doc)?;
            Ok(planner::allocate(data, loadout, node_id)?)
        })
    }

    /// Refunds `node_id` and every orphaned node in the active loadout, clearing choices on
    /// removed nodes and returning every removed node ID.
    ///
    /// # Errors
    ///
    /// Returns an error if `PoE 1` game data is not loaded, `node_id` is the free start node, or
    /// `node_id` does not exist in the tree.
    pub fn refund(&self, node_id: u32) -> Result<Vec<u32>, SessionError> {
        self.edit_with_data(|data, doc| {
            let loadout = active_loadout_mut(doc)?;
            Ok(planner::refund(data, loadout, node_id)?)
        })
    }

    /// Sets or clears the selected choice effect on an allocated choice node in the active
    /// loadout.
    ///
    /// # Errors
    ///
    /// Returns an error if game data is not loaded, the node is unknown, not a choice node, not
    /// allocated, or does not offer `effect_id`.
    pub fn set_choice(&self, node_id: u32, effect_id: Option<u32>) -> Result<(), SessionError> {
        self.edit_with_data(|data, doc| {
            let loadout = active_loadout_mut(doc)?;
            planner::set_choice(data, loadout, node_id, effect_id)?;
            Ok(())
        })
    }

    /// Selects an Atlas Master on the active `PoE 2` loadout, or clears the Master when `None`.
    ///
    /// Changing to a different Master clears all previously chosen Master keystones.
    ///
    /// # Errors
    ///
    /// Returns an error if game data is not loaded, the open tree does not support Atlas Masters,
    /// or `master_id` does not exist in the tree data.
    pub fn set_master(&self, master_id: Option<&str>) -> Result<(), SessionError> {
        self.edit_with_data(|data, doc| {
            let loadout = active_loadout_mut(doc)?;
            planner::set_master(data, loadout, master_id)?;
            Ok(())
        })
    }

    /// Toggles a Master keystone on the active `PoE 2` loadout, returning `true` if now selected
    /// or `false` if deselected.
    ///
    /// # Errors
    ///
    /// Returns an error if game data is not loaded, the open tree does not support Atlas Masters,
    /// no Master is selected, `keystone_id` does not belong to the active Master, or selecting it
    /// would exceed the Master's point limit.
    pub fn toggle_master_keystone(&self, keystone_id: &str) -> Result<bool, SessionError> {
        self.edit_with_data(|data, doc| {
            let loadout = active_loadout_mut(doc)?;
            Ok(planner::toggle_master_keystone(data, loadout, keystone_id)?)
        })
    }

    /// Clears all allocated nodes, choices, and Master picks of the active loadout while keeping
    /// its name.
    ///
    /// # Errors
    ///
    /// Returns an error if the active loadout index is out of bounds.
    pub fn reset_loadout(&self) -> Result<(), SessionError> {
        self.edit_doc(|doc| {
            let loadout = active_loadout_mut(doc)?;
            loadout.nodes.clear();
            loadout.choices.clear();
            loadout.master = None;
            Ok(())
        })
    }

    /// Switches the active loadout to `index`.
    ///
    /// # Errors
    ///
    /// Returns an error if `index` is out of bounds.
    pub fn switch_loadout(&self, index: usize) -> Result<(), SessionError> {
        self.edit_doc(|doc| {
            ensure_loadout_index(doc, index)?;
            doc.active_loadout = index;
            Ok(())
        })
    }

    /// Appends a new empty loadout (up to [`MAX_LOADOUTS`]), activates it, and returns its index.
    ///
    /// When `name` is `None`, assigns the first unused default label (`"Loadout 1"`..
    /// `"Loadout 3"`).
    ///
    /// # Errors
    ///
    /// Returns an error if the document already has [`MAX_LOADOUTS`] loadouts or if `name` is
    /// empty/whitespace.
    pub fn add_loadout(&self, name: Option<&str>) -> Result<usize, SessionError> {
        self.edit_doc(|doc| {
            if doc.loadouts.len() >= MAX_LOADOUTS {
                return Err(AtlasError::TooManyLoadouts {
                    count: doc.loadouts.len() + 1,
                    max: MAX_LOADOUTS,
                }
                .into());
            }
            let resolved = match name {
                Some(raw) => {
                    let trimmed = raw.trim();
                    if trimmed.is_empty() {
                        return Err(AtlasError::EmptyLoadoutName.into());
                    }
                    trimmed.to_owned()
                }
                None => next_default_loadout_name(&doc.loadouts),
            };
            doc.loadouts.push(AtlasLoadout::new(resolved));
            let index = doc.loadouts.len() - 1;
            doc.active_loadout = index;
            Ok(index)
        })
    }

    /// Renames the loadout at `index` to trimmed `name`.
    ///
    /// # Errors
    ///
    /// Returns an error if `index` is out of bounds or `name` is empty/whitespace.
    pub fn rename_loadout(&self, index: usize, name: &str) -> Result<(), SessionError> {
        self.edit_doc(|doc| {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                return Err(AtlasError::EmptyLoadoutName.into());
            }
            let count = doc.loadouts.len();
            let loadout = doc
                .loadouts
                .get_mut(index)
                .ok_or(AtlasError::LoadoutOutOfBounds { index, count })?;
            trimmed.clone_into(&mut loadout.name);
            Ok(())
        })
    }

    /// Deletes the loadout at `index`, keeping at least one loadout in the document.
    ///
    /// # Errors
    ///
    /// Returns an error if `index` is out of bounds or only one loadout remains.
    pub fn delete_loadout(&self, index: usize) -> Result<(), SessionError> {
        self.edit_doc(|doc| {
            ensure_loadout_index(doc, index)?;
            if doc.loadouts.len() <= 1 {
                return Err(AtlasError::CannotDeleteLastLoadout.into());
            }
            doc.loadouts.remove(index);
            if doc.active_loadout >= index && doc.active_loadout > 0 {
                doc.active_loadout -= 1;
            }
            Ok(())
        })
    }

    /// Switches the document ruleset variant (`Standard` or `Ruthless`), keeping all allocated
    /// node IDs and choices across loadouts.
    ///
    /// # Errors
    ///
    /// Returns an error if the variant is unsupported for the document's game, game data is not
    /// loaded, or the target variant is unavailable for the document's tree version.
    pub fn set_variant(&self, variant: AtlasVariant) -> Result<(), SessionError> {
        let mut state = self.lock();
        if state.doc.variant == variant {
            return Ok(());
        }
        if state.doc.game == Game::Poe2 && variant != AtlasVariant::Standard {
            return Err(AtlasError::UnsupportedVariant {
                game: Game::Poe2,
                variant,
            }
            .into());
        }
        let game_data = self.game_data.for_game(state.doc.game)?;
        let _ = game_data.atlas_tree(Some(&state.doc.tree_version), variant.into())?;
        let before = state.doc.clone();
        state.doc.variant = variant;
        state.commit_change(before);
        Ok(())
    }
}
