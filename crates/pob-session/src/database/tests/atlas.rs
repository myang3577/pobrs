//! Tests for the passives of the Atlas trees.

use super::*;
use crate::views::tree::nodes::{NodeChoice, TreeNodeView};

/// The number of entries of each kind.
fn kinds(entries: &[DatabaseEntry]) -> [usize; 4] {
    ["Keystone", "Notable", "Small passive", "Gateway"].map(|kind| {
        let entries = entries.iter();
        entries.filter(|entry| entry.kind() == Some(kind)).count()
    })
}

/// Checks that no entry shows twice and that each one has a text and an icon.
fn check(entries: &[DatabaseEntry]) {
    let mut seen = HashSet::new();
    for entry in entries {
        assert!(
            seen.insert((&entry.name, &entry.detail, &entry.lines)),
            "{entry:?}"
        );
        assert!(!entry.lines.is_empty(), "{entry:?}");
        assert!(matches!(entry.art, EntryArt::AtlasIcon(_)), "{entry:?}");
    }
}

fn passive(database: &Database, name: &str) -> Result<TreeNodeView, Box<dyn std::error::Error>> {
    match database.details(DatabaseCategory::Atlas, name)?.card {
        EntryCard::AtlasPassive(node) => Ok(*node),
        card => Err(format!("{name} is not an Atlas passive: {card:?}").into()),
    }
}

#[test]
fn the_poe1_atlas_has_each_passive_with_a_text_once() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let entries = database.entries(DatabaseCategory::Atlas);
    check(entries);
    assert_eq!(kinds(entries), [18, 213, 138, 2]);
    assert_eq!(kinds(entries).iter().sum::<usize>(), entries.len());

    // The tree breaks the line after "to".
    let ore = matching(entries, "\"to add an additional Modifier\"", None).rows;
    let names: Vec<_> = ore.iter().map(|&row| entries[row].name.as_str()).collect();
    assert!(names.contains(&"Bismuth Infusion"), "{names:?}");
    let exploration = passive(&database, "Thorough Exploration")?;
    assert_eq!(exploration.stats.len(), 1);
    Ok(())
}

#[test]
fn the_poe2_atlas_has_the_passives_of_each_tree() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let entries = database.entries(DatabaseCategory::Atlas);
    check(entries);
    assert_eq!(kinds(entries), [48, 124, 12, 0]);
    let trees: HashSet<_> = entries
        .iter()
        .flat_map(|entry| &entry.filters)
        .filter_map(|filter| match filter {
            EntryFilter::Tree(tree) => Some(tree.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        trees,
        HashSet::from([
            "Core",
            "Abyss",
            "Atziri's Temple",
            "Breach",
            "Delirium",
            "Expedition",
            "Ritual"
        ])
    );
    let breach = EntryFilter::Tree("Breach".to_owned());
    assert_eq!(matching(entries, "", Some(&breach)).rows.len(), 18);

    // A search finds a passive by one of its options, and its card has them.
    let chains = matching(entries, "\"Bolster Strength\"", None).rows;
    let chains: Vec<_> = chains.iter().map(|&row| &entries[row].name).collect();
    assert_eq!(chains, ["Shape the Chains"]);
    let Some(NodeChoice::Variant { variants }) = passive(&database, "Shape the Chains")?.choice
    else {
        return Err("Shape the Chains has no options".into());
    };
    assert_eq!(variants.len(), 3);
    Ok(())
}
