//! Weapon sets of the skill groups of a `PoE` 2 build.

use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::GameConstants;
pub use pob_poe2::calc::{FixedWeaponSets, GroupWeaponSets};

use super::resolve_eval_tree;
use crate::{BuildError, GameData};

/// Returns the weapon sets of each skill group of the active skill set, or `None` for a `PoE` 1
/// build.
///
/// # Errors
///
/// Returns [`BuildError::GameMismatch`] when `game_data` belongs to another game than `doc`, and
/// [`BuildError::UnknownTreeVersion`] when `game_data` does not have the tree of the active spec.
pub fn skill_group_weapon_sets(
    doc: &BuildDocument,
    game_data: &GameData,
) -> Result<Option<Vec<GroupWeaponSets>>, BuildError> {
    let GameConstants::Poe2(constants) = &game_data.constants else {
        return Ok(None);
    };
    let game = pob_poe2::calc::Poe2GameData {
        tree: resolve_eval_tree(doc, game_data)?,
        data: &game_data.data,
        constants,
        parser: game_data.poe2_parser()?,
        conquest_source: None,
    };
    pob_poe2::calc::skill_group_weapon_sets(doc, game)
        .map(Some)
        .map_err(|err| BuildError::Calc(err.to_string()))
}
