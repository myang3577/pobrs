//! The Synthesis implicits (`PoE` 1). The game data does not have their item types, so all of them
//! are one entry.

use pob_build::{AffixGroupOption, GameData, source_affixes};
use pob_data_gen::game_data::AffixSource;

use super::{ModifierList, ModifierRow, ModifierTier, counted};
use crate::database::{
    DatabaseEntry, DetailSection, EntryArt, EntryCard, EntryDetails, EntryFilter, SectionBody,
};

/// The key and the name of the entry.
const NAME: &str = "Synthesis implicits";
const NOTE: &str = "The game data does not say which item types can have each implicit.";

fn row(group: AffixGroupOption) -> ModifierRow {
    let tiers = group.tiers.into_iter().map(|tier| ModifierTier {
        name: format!("Level {}", tier.level),
        lines: tier.lines,
    });
    let mut tiers: Vec<ModifierTier> = tiers.collect();
    // Two item types can have the same tier.
    tiers.dedup();
    ModifierRow::tiered(tiers)
}

fn rows(game_data: &GameData) -> Vec<ModifierRow> {
    let groups = source_affixes(game_data, AffixSource::Synthesis, None);
    groups.into_iter().map(row).collect()
}

/// The entry of the implicits. `None` when the game has none.
pub(in crate::database) fn entry(game_data: &GameData) -> Option<DatabaseEntry> {
    let rows = rows(game_data);
    (!rows.is_empty()).then(|| DatabaseEntry {
        key: NAME.to_owned(),
        name: NAME.to_owned(),
        detail: counted(rows.len(), "implicit"),
        filters: vec![EntryFilter::Kind("Synthesis".to_owned())],
        lines: rows.into_iter().flat_map(ModifierRow::text).collect(),
        group: None,
        level: None,
        legacy_lines: Vec::new(),
        art: EntryArt::None,
    })
}

/// The details of the entry `key`. `None` when it is not the entry of the implicits.
pub(in crate::database) fn details(game_data: &GameData, key: &str) -> Option<EntryDetails> {
    (key == NAME).then(|| EntryDetails {
        card: EntryCard::Text(Vec::new()),
        sections: vec![DetailSection {
            title: "Implicits".to_owned(),
            body: SectionBody::Modifiers {
                note: Some(NOTE.to_owned()),
                is_legacy: false,
                lists: vec![ModifierList {
                    title: None,
                    rows: rows(game_data),
                }],
            },
        }],
    })
}
