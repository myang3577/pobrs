//! Tests of the committed `data/reference-<game>.json` files.

use std::collections::HashSet;
use std::path::Path;

use pob_core::Game;
use pob_data_gen::extract::pins::{game_pin, parse_pins};
use pob_data_gen::reference::{ReferenceCategory, ReferenceData, ReferenceEntry};

use super::{PINS_TOML, TestResult};

fn load(game: Game) -> Result<ReferenceData, String> {
    let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    ReferenceData::load_from_dir(game, &data_dir)
}

/// Checks that the entries have their own IDs, that the entries of a kind are next to each other,
/// and that each entry is clean.
fn check_entries(entries: &[ReferenceEntry], category: &str) {
    let ids: HashSet<_> = entries.iter().map(|entry| &entry.id).collect();
    assert_eq!(ids.len(), entries.len(), "{category} has an ID twice");
    let mut kinds: Vec<_> = entries.iter().map(|entry| &entry.kind).collect();
    kinds.dedup();
    let distinct: HashSet<_> = kinds.iter().collect();
    assert_eq!(distinct.len(), kinds.len(), "{category} mixes its kinds");
    for entry in entries {
        check_entry(entry);
    }
}

/// Checks that `entry` has a name, no marks of the game in its text, and full table rows.
fn check_entry(entry: &ReferenceEntry) {
    assert!(!entry.name.trim().is_empty(), "{entry:?}");
    for line in entry.text.iter().flatten() {
        assert!(!line.contains(['[', ']', '<', '>', '{', '}']), "{entry:?}");
    }
    for table in &entry.tables {
        let width = table.columns.len();
        assert!(table.rows.iter().all(|row| row.len() == width), "{entry:?}");
    }
}

#[test]
fn the_committed_reference_data_matches_the_pins_and_has_clean_entries() -> TestResult {
    let pins = parse_pins(PINS_TOML)?;
    for game in [Game::Poe1, Game::Poe2] {
        let data = load(game)?;
        assert_eq!(Some(data.client_build), game_pin(&pins, game)?.client_build);
        for (category, entries) in &data.entries {
            check_entries(entries, &format!("{game} {category:?}"));
        }
    }
    Ok(())
}

#[test]
fn the_scarabs_are_the_last_fragments_and_essences_have_their_modifiers() -> TestResult {
    let data = load(Game::Poe1)?;
    let last = data.entries[&ReferenceCategory::Fragments].last();
    assert_eq!(
        last.map(|entry| entry.kind.as_str()),
        Some("Scarabs (legacy)")
    );
    for game in [Game::Poe1, Game::Poe2] {
        let data = load(game)?;
        let currency = data.entries[&ReferenceCategory::Currency].iter();
        let mut essences = currency.filter(|entry| entry.kind == "Essences").peekable();
        assert!(essences.peek().is_some(), "{game} has essences");
        let plain: Vec<_> = essences.filter(|entry| entry.tables.is_empty()).collect();
        assert!(
            plain.len() < 3,
            "{game} essences without modifiers: {plain:?}"
        );
    }
    Ok(())
}
