//! Runes on the character, without an item (`ItemsTab.lua:34-40`, `:190-199`, and `:267-310`).

use pob_core::build_xml::{CharacterRune, ItemSet};
use pob_core::mod_db::{EvalConfig, ModStore};
use pob_data_gen::game_data::{GameDataBundle, RuneDef, RuneSlotMods};

use crate::calc::setup::Env;

/// The rune slots of the character and the item type whose runes each one takes.
pub const CHARACTER_RUNE_SLOTS: [(&str, &str); 5] = [
    ("Helmet Rune #1", "helmet"),
    ("Body Armour Rune #1", "body armour"),
    ("Body Armour Rune #2", "body armour"),
    ("Gloves Rune #1", "gloves"),
    ("Boots Rune #1", "boots"),
];

/// The runes that fit a rune slot of the character, with the modifiers that each one gives there.
pub fn character_rune_options<'a>(
    slot: &str,
    data: &'a GameDataBundle,
) -> impl Iterator<Item = (&'a RuneDef, &'a RuneSlotMods)> {
    let item_type = CHARACTER_RUNE_SLOTS
        .iter()
        .find(|(name, _)| *name == slot)
        .map(|(_, item_type)| *item_type);
    data.runes.iter().filter_map(move |rune| {
        let mods = rune.slots.iter().find(|mods| {
            mods.can_socket_in_chakra_slots
                && item_type.is_some_and(|kind| mods.slot == kind || mods.slot == "armour")
        })?;
        Some((rune, mods))
    })
}

/// Adds the modifiers of the runes on the character (`CalcSetup.lua:1215-1228`). Bonded
/// modifiers do not apply.
pub(in crate::calc::items) fn apply(
    env: &mut Env,
    set: &ItemSet,
    data: &GameDataBundle,
    augment_names: &mut Vec<String>,
) {
    if !env
        .db
        .flag(&["SocketRunesOnCharacter"], &EvalConfig::default())
    {
        return;
    }
    for CharacterRune { slot, rune, .. } in &set.character_runes {
        let Some((_, mods)) =
            character_rune_options(slot, data).find(|(option, _)| option.name == *rune)
        else {
            continue;
        };
        augment_names.push(rune.clone());
        for line in &mods.lines {
            env.add_line(line, &format!("Rune:{rune}"));
        }
    }
}
