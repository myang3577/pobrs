//! Weapon sets of the skill groups of a `PoE` 2 build.

use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::GameConstants;
pub use pob_poe2::calc::{FixedWeaponSets, GroupWeaponSets};

use super::resolve_eval_tree;
use crate::{AppError, GameBundle};

/// Returns the weapon sets of each skill group of the active skill set, or `None` for a `PoE` 1
/// build.
///
/// # Errors
///
/// Returns [`AppError::GameMismatch`] when `bundle` belongs to another game than `doc`, and
/// [`AppError::UnknownTreeVersion`] when `bundle` does not have the tree of the active spec.
pub fn skill_group_weapon_sets(
    doc: &BuildDocument,
    bundle: &GameBundle,
) -> Result<Option<Vec<GroupWeaponSets>>, AppError> {
    let GameConstants::Poe2(constants) = &bundle.constants else {
        return Ok(None);
    };
    let game = pob_poe2::calc::Poe2GameData {
        tree: resolve_eval_tree(doc, bundle)?,
        data: &bundle.data,
        constants,
        conquest_source: None,
    };
    Ok(Some(pob_poe2::calc::skill_group_weapon_sets(doc, game)))
}
