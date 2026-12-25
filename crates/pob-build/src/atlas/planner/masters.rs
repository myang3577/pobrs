//! The active Atlas Master, the Master keystone picks, and their validation (`PoE 2`).
//!
//! A loadout picks any keystones of each Master, up to the point budget of the Master. At most one
//! Master is active, and only its keystones have an effect. The other Masters keep their picks.

use pob_data_gen::tree::AtlasTreeData;
use pob_data_gen::tree::atlas::AtlasMaster;

use super::super::{AtlasError, AtlasLoadout};
use super::AtlasPoints;

/// The Master that offers `keystone_id`.
fn master_of<'a>(
    data: &'a AtlasTreeData,
    keystone_id: &str,
) -> Result<&'a AtlasMaster, AtlasError> {
    data.masters
        .iter()
        .find(|master| master.keystone(keystone_id).is_some())
        .ok_or_else(|| AtlasError::UnknownMasterKeystone(keystone_id.to_owned()))
}

/// Returns the keystones of `master` that `loadout` picks against the point budget of `master`.
#[must_use]
pub fn points_of_master(master: &AtlasMaster, loadout: &AtlasLoadout) -> AtlasPoints {
    AtlasPoints {
        used: master
            .keystones
            .iter()
            .filter(|keystone| loadout.master_keystones.contains(&keystone.id))
            .count(),
        budget: master.points as usize,
    }
}

/// Returns the picked Atlas Master keystones of `loadout` against the point budgets of all
/// Masters in `data`.
///
/// Returns `0 / 0` when the tree defines no Atlas Masters (`PoE 1`).
#[must_use]
pub fn master_points(data: &AtlasTreeData, loadout: &AtlasLoadout) -> AtlasPoints {
    AtlasPoints {
        used: loadout.master_keystones.len(),
        budget: data
            .masters
            .iter()
            .map(|master| master.points as usize)
            .sum(),
    }
}

fn require_masters(data: &AtlasTreeData) -> Result<(), AtlasError> {
    if data.masters.is_empty() {
        return Err(AtlasError::MasterNotSupported {
            loadout: 0,
            game: data.tree.game,
        });
    }
    Ok(())
}

fn require_master(data: &AtlasTreeData, master_id: &str) -> Result<(), AtlasError> {
    match data.master(master_id) {
        Some(_) => Ok(()),
        None => Err(AtlasError::UnknownMaster(master_id.to_owned())),
    }
}

/// Makes `master_id` the active Master of `loadout`, or no Master when `None`. The keystone picks
/// do not change.
///
/// # Errors
///
/// Returns [`AtlasError::MasterNotSupported`] if `data` has no Masters (`PoE 1`), or
/// [`AtlasError::UnknownMaster`] if `data` has no Master `master_id`.
pub fn set_active_master(
    data: &AtlasTreeData,
    loadout: &mut AtlasLoadout,
    master_id: Option<&str>,
) -> Result<(), AtlasError> {
    require_masters(data)?;
    if let Some(id) = master_id {
        require_master(data, id)?;
    }
    loadout.active_master = master_id.map(str::to_owned);
    Ok(())
}

/// Toggles `keystone_id` on `loadout`, returning `true` when picked and `false` when removed.
///
/// A pick also activates the Master of the keystone when no Master is active.
///
/// # Errors
///
/// Returns [`AtlasError::MasterNotSupported`] if `data` has no Masters (`PoE 1`),
/// [`AtlasError::UnknownMasterKeystone`] if no Master offers `keystone_id`, or
/// [`AtlasError::TooManyMasterKeystones`] if the Master has no points left for a new pick.
pub fn toggle_master_keystone(
    data: &AtlasTreeData,
    loadout: &mut AtlasLoadout,
    keystone_id: &str,
) -> Result<bool, AtlasError> {
    require_masters(data)?;
    let master = master_of(data, keystone_id)?;
    if loadout.master_keystones.remove(keystone_id) {
        return Ok(false);
    }
    if points_of_master(master, loadout).remaining() == 0 {
        return Err(too_many_keystones(master));
    }
    loadout.master_keystones.insert(keystone_id.to_owned());
    if loadout.active_master.is_none() {
        loadout.active_master = Some(master.id.clone());
    }
    Ok(true)
}

fn too_many_keystones(master: &AtlasMaster) -> AtlasError {
    AtlasError::TooManyMasterKeystones {
        master: master.id.clone(),
        max: master.points,
    }
}

/// Validates a loadout's Atlas Masters against `data`: the active Master and each keystone are
/// known, and the picks of each Master are within its point budget.
pub(super) fn validate_masters(
    data: &AtlasTreeData,
    loadout: &AtlasLoadout,
) -> Result<(), AtlasError> {
    if !loadout.uses_masters() {
        return Ok(());
    }
    require_masters(data)?;
    if let Some(id) = &loadout.active_master {
        require_master(data, id)?;
    }
    for keystone_id in &loadout.master_keystones {
        master_of(data, keystone_id)?;
    }
    match data
        .masters
        .iter()
        .find(|master| points_of_master(master, loadout).is_over_budget())
    {
        Some(master) => Err(too_many_keystones(master)),
        None => Ok(()),
    }
}
