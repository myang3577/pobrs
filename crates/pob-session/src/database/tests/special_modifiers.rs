//! Tests for the modifiers that are not in the affix pools: the enchantments, the Crucible
//! modifiers, and the Synthesis implicits.

use super::*;

/// The lists of the section `title` of `details`, and whether they are legacy.
fn lists<'a>(details: &'a EntryDetails, title: &str) -> Option<(&'a [ModifierList], bool)> {
    match section(details, title)? {
        SectionBody::Modifiers {
            lists, is_legacy, ..
        } => Some((lists, *is_legacy)),
        _ => None,
    }
}

fn titles(lists: &[ModifierList]) -> Vec<&str> {
    let titles = lists.iter().filter_map(|list| list.title.as_deref());
    titles.collect()
}

/// The row `label` of `lists`.
fn row<'a>(lists: &'a [ModifierList], label: &str) -> Option<&'a ModifierRow> {
    let mut rows = lists.iter().flat_map(|list| &list.rows);
    rows.find(|row| row.label == label)
}

/// The tiers of `row`, each with its name and its lines.
fn tiers_of(row: &ModifierRow) -> Vec<(&str, &[String])> {
    let tiers = row.tiers.iter();
    tiers
        .map(|tier| (tier.name.as_str(), tier.lines.as_slice()))
        .collect()
}

#[test]
fn an_item_type_shows_its_enchantments_by_source() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let types = [
        (
            DatabaseCategory::Modifiers,
            "Boots (Armour)",
            &[
                "Eternal Labyrinth",
                "Merciless Labyrinth",
                "Cruel Labyrinth",
            ][..],
        ),
        (
            DatabaseCategory::Bases,
            "Astral Plate",
            &["Heist", "Harvest"],
        ),
        (
            DatabaseCategory::Bases,
            "Granite Flask",
            &["Enkindling Orb", "Instilling Orb"],
        ),
        (
            DatabaseCategory::Bases,
            "Leather Belt",
            &["Dedication to the Goddess"],
        ),
    ];
    for (category, name, sources) in types {
        let details = database.details(category, name)?;
        let shown = lists(&details, "Enchantments").ok_or(name)?;
        assert_eq!((titles(shown.0), shown.1), (sources.to_vec(), false));
        assert!(lists(&details, "Enchantments (legacy)").is_none());
    }
    let flask = database.details(DatabaseCategory::Bases, "Granite Flask")?;
    let (flask, _) = lists(&flask, "Enchantments").ok_or("no enchantments")?;
    let effect = "(60-70)% increased effect / Gains no Charges during Effect";
    assert!(row(flask, effect).is_some());
    let amulet = database.details(DatabaseCategory::Bases, "Onyx Amulet")?;
    assert!(lists(&amulet, "Enchantments").is_none());
    Ok(())
}

#[test]
fn a_helmet_shows_the_legacy_enchantments_of_each_skill() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let helmet = database.details(DatabaseCategory::Bases, "Hubris Circlet")?;
    assert!(lists(&helmet, "Enchantments").is_none());
    let (skills, is_legacy) = lists(&helmet, "Enchantments (legacy)").ok_or("no enchantments")?;
    assert!(is_legacy);
    let fireball = row(skills, "Fireball").ok_or("no Fireball")?;
    let tiers = tiers_of(fireball);
    let names: Vec<&str> = tiers.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["Eternal Labyrinth", "Merciless Labyrinth"]);
    assert!(fireball.is_skill && !tiers[0].1.is_empty());
    let mut rows = skills.iter().flat_map(|list| &list.rows);
    assert!(rows.all(|row| !row.label.contains("DNT")));
    Ok(())
}

#[test]
fn a_weapon_shows_the_crucible_modifiers_of_normal_items() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let title = "Crucible (legacy)";
    let sword = database.details(DatabaseCategory::Bases, "Ancient Sword")?;
    let (nodes, is_legacy) = lists(&sword, title).ok_or("no Crucible modifiers")?;
    assert!(is_legacy);
    assert!(titles(nodes).starts_with(&["Node 1"]) && titles(nodes).contains(&"Nodes 3 and 4"));
    let fire = row(nodes, "Adds 42 to 63 Fire Damage").ok_or("no fire damage")?;
    let names: Vec<&str> = fire.tiers.iter().map(|tier| tier.name.as_str()).collect();
    assert_eq!(names, ["Tier 5", "Tier 4", "Tier 3", "Tier 2", "Tier 1"]);
    assert_eq!(fire.detail, "5 tiers");
    // The unique staff has these, and a passive shows its name.
    let mut rows = nodes.iter().flat_map(|list| &list.rows);
    assert!(rows.all(|row| !row.label.contains("Supported by Level 30")));
    let mut allocates = nodes.iter().flat_map(|list| &list.rows);
    assert!(allocates.all(|row| {
        let passive = row.label.split_once("Allocates ");
        passive.is_none_or(|(_, name)| !name.starts_with(|letter: char| letter.is_ascii_digit()))
    }));

    let shield = database.details(DatabaseCategory::Modifiers, "Shield (Armour)")?;
    assert!(lists(&shield, title).is_some());
    let armour = database.details(DatabaseCategory::Bases, "Astral Plate")?;
    assert!(lists(&armour, title).is_none());
    Ok(())
}

#[test]
fn the_synthesis_implicits_are_one_entry() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let details = database.details(DatabaseCategory::Modifiers, "Synthesis implicits")?;
    let Some(SectionBody::Modifiers {
        note: Some(note),
        is_legacy: false,
        lists,
    }) = section(&details, "Implicits")
    else {
        return Err("no implicits".into());
    };
    assert_eq!(
        note,
        "The game data does not say which item types can have each implicit."
    );
    let reflected = row(lists, "Prevent +(24-30)% of Reflected Damage").ok_or("no implicit")?;
    let line = |text: &str| vec![format!("Prevent +({text})% of Reflected Damage")];
    let expected = [
        ("Level 56", &line("24-30")[..]),
        ("Level 48", &line("17-23")),
        ("Level 36", &line("10-16")),
    ];
    assert_eq!(tiers_of(reflected), expected);
    let rows: Vec<&ModifierRow> = lists.iter().flat_map(|list| &list.rows).collect();
    assert!(rows.len() > 400);
    let has_no_repeats = |row: &&ModifierRow| row.tiers.windows(2).all(|pair| pair[0] != pair[1]);
    assert!(rows.iter().all(has_no_repeats));

    let poe2 = Database::open(Game::Poe2)?;
    let entries = poe2.entries(DatabaseCategory::Modifiers);
    assert!(entries.iter().all(|entry| entry.legacy_lines.is_empty()));
    assert!(
        entries
            .iter()
            .all(|entry| entry.kind() != Some("Synthesis"))
    );
    Ok(())
}

#[test]
fn a_search_finds_the_legacy_modifiers_after_the_others() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let category = DatabaseCategory::Modifiers;
    let edict = found(&database, category, "\"Trigger Edict of Flames\"");
    assert!(edict.contains(&"Gloves (Armour)"), "{edict:?}");
    // A lower tier has another number.
    let implicit = "\"Prevent +(10-16)% of Reflected Damage\"";
    assert_eq!(
        found(&database, category, implicit),
        ["Synthesis implicits"]
    );

    let entries = database.entries(category);
    let only_legacy = matching(entries, "\"increased Fireball\"", None);
    assert_eq!(only_legacy.best, Some(MatchRank::Legacy));
    let is_helmet = |&row: &usize| entries[row].kind() == Some("Helmet");
    assert!(only_legacy.rows.iter().all(is_helmet));

    // An amulet can have the word in an affix, and a helmet only in a legacy enchantment.
    let mixed = matching(entries, "vitality", None);
    let has_text = |row: &usize| {
        let lines = entries[*row].lines.iter();
        let mut lines = lines.map(|line| line.to_lowercase());
        lines.any(|line| line.contains("vitality"))
    };
    let current = mixed.rows.iter().take_while(|row| has_text(row)).count();
    assert!(current > 0 && current < mixed.rows.len());
    assert!(!mixed.rows.iter().skip(current).any(has_text));
    Ok(())
}
