//! Atlas Master keystone picks and their validation (`PoE 2`).
//!
//! All Atlas Masters are active at once. A loadout picks any keystones of a Master, up to the
//! point budget of the Master.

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

/// Toggles `keystone_id` on `loadout`, returning `true` when picked and `false` when removed.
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
    if data.masters.is_empty() {
        return Err(AtlasError::MasterNotSupported {
            loadout: 0,
            game: data.tree.game,
        });
    }
    let master = master_of(data, keystone_id)?;
    if loadout.master_keystones.remove(keystone_id) {
        return Ok(false);
    }
    if points_of_master(master, loadout).remaining() == 0 {
        return Err(too_many_keystones(master));
    }
    loadout.master_keystones.insert(keystone_id.to_owned());
    Ok(true)
}

fn too_many_keystones(master: &AtlasMaster) -> AtlasError {
    AtlasError::TooManyMasterKeystones {
        master: master.id.clone(),
        max: master.points,
    }
}

/// Validates a loadout's Atlas Master keystones against `data`: each is known, and the picks of
/// each Master are within its point budget.
pub(super) fn validate_master_picks(
    data: &AtlasTreeData,
    loadout: &AtlasLoadout,
) -> Result<(), AtlasError> {
    if loadout.master_keystones.is_empty() {
        return Ok(());
    }
    if data.masters.is_empty() {
        return Err(AtlasError::MasterNotSupported {
            loadout: 0,
            game: data.tree.game,
        });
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
