//! Atlas Master keystone picks and their validation (`PoE 2`).
//!
//! All Atlas Masters are active at once. Each Master offers one keystone pick per level row.

use std::collections::BTreeSet;

use pob_data_gen::tree::AtlasTreeData;
use pob_data_gen::tree::atlas::{AtlasMaster, AtlasMasterKeystone, MASTER_KEYSTONE_ROWS};

use super::super::{AtlasError, AtlasLoadout};
use super::AtlasPoints;

/// The picks one Master allows: one keystone per level row.
const PICKS_PER_MASTER: usize = MASTER_KEYSTONE_ROWS as usize;

/// The Master that offers `keystone_id`, and the keystone.
fn find_keystone<'a>(
    data: &'a AtlasTreeData,
    keystone_id: &str,
) -> Option<(&'a AtlasMaster, &'a AtlasMasterKeystone)> {
    data.masters.iter().find_map(|master| {
        master
            .keystone(keystone_id)
            .map(|keystone| (master, keystone))
    })
}

/// Returns the picked Atlas Master keystones of `loadout` against the picks of all Masters in
/// `data` (one per level row of each Master).
///
/// Returns `0 / 0` when the tree defines no Atlas Masters (`PoE 1`).
#[must_use]
pub fn master_points(data: &AtlasTreeData, loadout: &AtlasLoadout) -> AtlasPoints {
    AtlasPoints {
        used: loadout.master_keystones.len(),
        budget: data.masters.len() * PICKS_PER_MASTER,
    }
}

/// Toggles `keystone_id` on `loadout`, returning `true` when picked and `false` when removed.
///
/// A pick replaces the other pick of the same Master in the same level row.
///
/// # Errors
///
/// Returns [`AtlasError::MasterNotSupported`] if `data` has no Masters (`PoE 1`), or
/// [`AtlasError::UnknownMasterKeystone`] if no Master offers `keystone_id`.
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
    let (master, keystone) = find_keystone(data, keystone_id)
        .ok_or_else(|| AtlasError::UnknownMasterKeystone(keystone_id.to_owned()))?;
    if loadout.master_keystones.remove(keystone_id) {
        return Ok(false);
    }
    for other in &master.keystones {
        if other.row == keystone.row {
            loadout.master_keystones.remove(&other.id);
        }
    }
    loadout.master_keystones.insert(keystone_id.to_owned());
    Ok(true)
}

/// Validates a loadout's Atlas Master keystones against `data`: each is known, and each Master
/// has at most one pick per level row.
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
    let mut rows = BTreeSet::new();
    for keystone_id in &loadout.master_keystones {
        let (master, keystone) = find_keystone(data, keystone_id)
            .ok_or_else(|| AtlasError::UnknownMasterKeystone(keystone_id.clone()))?;
        if !rows.insert((master.id.as_str(), keystone.row)) {
            return Err(AtlasError::TwoMasterKeystonesInRow {
                master: master.id.clone(),
                row: keystone.row,
            });
        }
    }
    Ok(())
}
