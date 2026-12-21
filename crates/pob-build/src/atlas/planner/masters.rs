//! Atlas Master selection, keystone toggles, point budgets, and data validation (`PoE 2`).

use pob_data_gen::tree::AtlasTreeData;

use super::super::{AtlasError, AtlasLoadout, AtlasMasterPicks, MAX_MASTER_POINTS};
use super::AtlasPoints;

/// Effective keystone point cap for a Master from `data`, clamped to [`MAX_MASTER_POINTS`].
fn master_point_limit(points: u32) -> usize {
    (points as usize).min(MAX_MASTER_POINTS)
}

/// Returns the Atlas Master keystone usage and budget for `loadout` against `data`.
///
/// Returns `0 / 0` when the tree defines no Atlas Masters (`PoE 1`). When a Master is selected,
/// returns its keystone count against its point budget; otherwise returns `0` against the
/// maximum Master point budget in `data` (`4` in `PoE 2` 1.0).
#[must_use]
pub fn master_points(data: &AtlasTreeData, loadout: &AtlasLoadout) -> AtlasPoints {
    if data.masters.is_empty() {
        return AtlasPoints { used: 0, budget: 0 };
    }
    if let Some(picks) = &loadout.master
        && let Some(master) = data.master(&picks.master)
    {
        return AtlasPoints {
            used: picks.keystones.len(),
            budget: master_point_limit(master.points),
        };
    }
    let budget = data
        .masters
        .iter()
        .map(|master| master_point_limit(master.points))
        .max()
        .unwrap_or(0);
    AtlasPoints { used: 0, budget }
}

/// Selects `master_id` on `loadout`, or clears the Master selection when `None`.
///
/// Switching to a different Master clears all previously chosen Master keystones. Re-selecting the
/// already-active Master keeps its keystones unchanged.
///
/// # Errors
///
/// Returns [`AtlasError::MasterNotSupported`] if `data` defines no Atlas Masters (`PoE 1`), or
/// [`AtlasError::UnknownMaster`] if `master_id` does not exist in `data`.
pub fn set_master(
    data: &AtlasTreeData,
    loadout: &mut AtlasLoadout,
    master_id: Option<&str>,
) -> Result<(), AtlasError> {
    let Some(id) = master_id else {
        loadout.master = None;
        return Ok(());
    };
    if data.masters.is_empty() {
        return Err(AtlasError::MasterNotSupported {
            loadout: 0,
            game: data.tree.game,
        });
    }
    if data.master(id).is_none() {
        return Err(AtlasError::UnknownMaster(id.to_owned()));
    }
    if loadout
        .master
        .as_ref()
        .is_some_and(|picks| picks.master == id)
    {
        return Ok(());
    }
    loadout.master = Some(AtlasMasterPicks::new(id));
    Ok(())
}

/// Toggles `keystone_id` on the active Atlas Master of `loadout`, returning `true` when selected
/// and `false` when deselected.
///
/// # Errors
///
/// Returns [`AtlasError`] if `data` has no Masters, no Master is selected, the Master or
/// `keystone_id` is unknown to `data`, or selecting would exceed the Master's point limit.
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
    let picks = loadout
        .master
        .as_mut()
        .ok_or(AtlasError::NoMasterSelected)?;
    let master = data
        .master(&picks.master)
        .ok_or_else(|| AtlasError::UnknownMaster(picks.master.clone()))?;
    if master.keystone(keystone_id).is_none() {
        return Err(AtlasError::UnknownMasterKeystone {
            master: master.id.clone(),
            keystone: keystone_id.to_owned(),
        });
    }
    if picks.keystones.remove(keystone_id) {
        return Ok(false);
    }
    let max = master_point_limit(master.points);
    if picks.keystones.len() >= max {
        return Err(AtlasError::TooManyMasterKeystones {
            loadout: 0,
            count: picks.keystones.len() + 1,
            max,
        });
    }
    picks.keystones.insert(keystone_id.to_owned());
    Ok(true)
}

/// Validates a loadout's Atlas Master and selected keystones against `data`.
pub(super) fn validate_master_picks(
    data: &AtlasTreeData,
    loadout: &AtlasLoadout,
) -> Result<(), AtlasError> {
    let Some(picks) = &loadout.master else {
        return Ok(());
    };
    if data.masters.is_empty() {
        return Err(AtlasError::MasterNotSupported {
            loadout: 0,
            game: data.tree.game,
        });
    }
    let master = data
        .master(&picks.master)
        .ok_or_else(|| AtlasError::UnknownMaster(picks.master.clone()))?;
    let max = master_point_limit(master.points);
    if picks.keystones.len() > max {
        return Err(AtlasError::TooManyMasterKeystones {
            loadout: 0,
            count: picks.keystones.len(),
            max,
        });
    }
    for keystone_id in &picks.keystones {
        if master.keystone(keystone_id).is_none() {
            return Err(AtlasError::UnknownMasterKeystone {
                master: master.id.clone(),
                keystone: keystone_id.clone(),
            });
        }
    }
    Ok(())
}
