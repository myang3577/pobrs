//! Weapon sets of the skill groups of a `PoE` 2 build.

use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::GameConstants;
pub use pob_poe2::calc::{FixedWeaponSets, GroupWeaponSets};

use super::resolve_eval_tree;
use crate::build_state::active_item_set_ref;
use crate::{BuildError, GameData};

/// Weapon sets of the weapon swap, which each character has.
pub const WEAPON_SWAP_SETS: u32 = 2;

/// Number of weapon sets of `doc` (`Poe2CharacterConstants::weapon_set_count`). `PoE` 1 builds and
/// builds without game data have those of the weapon swap and the active one. `additional_set` is
/// the flag `AdditionalWeaponSet` of the calculation.
#[must_use]
pub fn weapon_set_count(
    doc: &BuildDocument,
    constants: Option<&GameConstants>,
    additional_set: bool,
) -> u32 {
    let active = active_item_set_ref(doc).map_or(1, |set| set.weapon_set);
    match constants {
        Some(GameConstants::Poe2(constants)) => constants
            .character
            .weapon_set_count(active == 3, additional_set),
        _ => WEAPON_SWAP_SETS.max(active),
    }
}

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
