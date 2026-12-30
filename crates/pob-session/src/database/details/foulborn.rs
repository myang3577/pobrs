//! The Foulborn modifiers of a unique item.

use pob_build::GameData;
use pob_data_gen::game_data::FoulbornModDef;

use super::{DetailSection, SectionBody};

/// The modifiers of the unique item `name` that have a Foulborn form. Only `PoE` 1 has them.
fn foulborn_mods(game_data: &GameData, name: &str) -> Vec<FoulbornModDef> {
    let mods = game_data.data.foulborn.iter();
    mods.filter(|def| def.unique == name).cloned().collect()
}

/// The Foulborn texts of the unique item `name` that a search finds.
pub(in crate::database) fn search_lines(game_data: &GameData, name: &str) -> Vec<String> {
    let mods = foulborn_mods(game_data, name);
    // The game puts this word before the name of the item.
    let word = (!mods.is_empty()).then(|| "Foulborn".to_owned());
    let lines = mods.into_iter().flat_map(|def| def.mutated);
    word.into_iter().chain(lines).collect()
}

/// The section with the Foulborn modifiers of the unique item `name`. `None` without one.
pub(super) fn section(game_data: &GameData, name: &str) -> Option<DetailSection> {
    let mods = foulborn_mods(game_data, name);
    (!mods.is_empty()).then(|| DetailSection {
        title: "Foulborn modifiers".to_owned(),
        body: SectionBody::Foulborn(mods),
    })
}
