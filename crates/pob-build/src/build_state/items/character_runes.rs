//! Runes on the character, without an item (`PoE` 2).

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, CharacterRune, Unmodeled};
use pob_data_gen::game_data::GameDataBundle;
use pob_poe2::calc::character_runes::{CHARACTER_RUNE_SLOTS, character_rune_options};

use super::{active_item_set_ref, ensure_active_item_set_mut};
use crate::BuildError;
use crate::build_state::BuildState;

/// Name of the rune of an empty slot in a build file.
const NO_RUNE: &str = "None";

/// A rune that fits a rune slot of the character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterRuneOption {
    /// Rune name.
    pub name: String,
    /// Base item metadata path, which keys the item art.
    pub base_id: String,
    /// Modifier lines that the rune gives in the slot.
    pub lines: Vec<String>,
}

/// A rune slot of the character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterRuneSlot {
    /// Slot name, for example `Body Armour Rune #1`.
    pub slot: String,
    /// Name of the rune in the slot.
    pub rune: Option<String>,
    /// Base item metadata path of `rune`. `None` for an empty slot and for an unknown rune.
    pub rune_base_id: Option<String>,
    /// Runes that fit the slot, sorted by name.
    pub options: Vec<CharacterRuneOption>,
}

/// The rune slots of the character of a `PoE` 2 build.
#[must_use]
pub fn character_rune_slots(doc: &BuildDocument, data: &GameDataBundle) -> Vec<CharacterRuneSlot> {
    if doc.game != Game::Poe2 {
        return Vec::new();
    }
    let runes = active_item_set_ref(doc).map_or(&[][..], |set| &set.character_runes);
    CHARACTER_RUNE_SLOTS
        .iter()
        .map(|(slot, _)| {
            let mut options: Vec<_> = character_rune_options(slot, data)
                .map(|(rune, mods)| CharacterRuneOption {
                    name: rune.name.clone(),
                    base_id: rune.base_id.clone(),
                    lines: mods.lines.clone(),
                })
                .collect();
            options.sort_by(|a, b| a.name.cmp(&b.name));
            let rune = runes
                .iter()
                .find(|entry| entry.slot == *slot && entry.rune != NO_RUNE)
                .map(|entry| entry.rune.clone());
            let known = data
                .runes
                .iter()
                .find(|def| Some(&def.name) == rune.as_ref());
            CharacterRuneSlot {
                slot: (*slot).to_owned(),
                rune_base_id: known.map(|def| def.base_id.clone()),
                rune,
                options,
            }
        })
        .collect()
}

impl BuildState {
    /// Puts a rune in a rune slot of the character, or empties the slot.
    ///
    /// # Errors
    ///
    /// Returns an error if no `PoE` 2 build is active, its game data is not loaded, the slot does
    /// not exist, or the rune does not fit the slot.
    pub fn set_character_rune(&mut self, slot: &str, rune: Option<&str>) -> Result<(), BuildError> {
        self.recorded(|state| {
            let game = state.active_build_ref()?.game;
            if game != Game::Poe2 || !CHARACTER_RUNE_SLOTS.iter().any(|(name, _)| *name == slot) {
                return Err(BuildError::InvalidInput(format!(
                    "invalid {game:?} character rune slot '{slot}'"
                )));
            }
            if let Some(rune) = rune {
                let game_data = state
                    .game_data(game)
                    .ok_or(BuildError::GameDataNotLoaded(game))?;
                if !character_rune_options(slot, &game_data.data).any(|(def, _)| def.name == rune) {
                    return Err(BuildError::InvalidInput(format!(
                        "rune '{rune}' does not fit slot '{slot}'"
                    )));
                }
            }
            let runes = &mut ensure_active_item_set_mut(state.active_build_mut()?).character_runes;
            let name = rune.unwrap_or(NO_RUNE);
            if let Some(entry) = runes.iter_mut().find(|entry| entry.slot == slot) {
                name.clone_into(&mut entry.rune);
            } else {
                runes.push(CharacterRune {
                    slot: slot.to_owned(),
                    rune: name.to_owned(),
                    unmodeled: Unmodeled::default(),
                });
            }
            Ok(())
        })
    }
}
