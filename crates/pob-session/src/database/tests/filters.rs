//! Tests for the filters of the lists.

use super::*;

#[test]
fn gems_and_ascendancy_passives_have_their_filters() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let names = |category, filter: &EntryFilter| -> Vec<&str> {
        let entries = database.entries(category);
        let rows = matching(entries, "", Some(filter)).rows;
        rows.into_iter()
            .map(|row| entries[row].name.as_str())
            .collect()
    };
    let blue = names(
        DatabaseCategory::Gems,
        &EntryFilter::Attribute(Attribute::Intelligence),
    );
    assert!(blue.contains(&"Fireball") && !blue.contains(&"Cleave"));
    let fire = names(DatabaseCategory::Gems, &EntryFilter::Tag("Fire".to_owned()));
    assert!(fire.contains(&"Fireball") && !fire.contains(&"Frostbolt"));
    let templar = names(
        DatabaseCategory::Passives,
        &EntryFilter::Class("Templar".to_owned()),
    );
    assert!(templar.contains(&"Augury of Penitence") && !templar.contains(&"Resolute Technique"));
    let inquisitor = names(
        DatabaseCategory::Passives,
        &EntryFilter::Ascendancy("Inquisitor".to_owned()),
    );
    assert!(inquisitor.contains(&"Augury of Penitence"));
    assert!(inquisitor.len() < templar.len());
    Ok(())
}

#[test]
fn uniques_have_the_leagues_that_added_them() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let uniques = database.entries(DatabaseCategory::Uniques);
    let filters = filters(uniques);
    let leagues = filters.keys().filter_map(|filter| match filter {
        EntryFilter::League(league) => Some(league.as_str()),
        _ => None,
    });
    let leagues: Vec<&str> = leagues.collect();
    let count = |name: &str| {
        leagues
            .iter()
            .filter(|league| league.contains(name))
            .count()
    };
    // The item texts write one league as `Talisman`, `Talisman Standard`, and `Talisman Hardcore`.
    assert_eq!(
        [count("Talisman"), count("Settlers"), count(",")],
        [1, 1, 0]
    );
    let breach = &filters[&EntryFilter::League("Breach".to_owned())];
    let mut names = breach.iter().map(|&row| uniques[row].name.as_str());
    assert!(names.any(|name| name == "Tulfall"));
    Ok(())
}

#[test]
fn gems_have_the_tiers_of_their_uncut_gems() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let gems = database.entries(DatabaseCategory::Gems);
    let tier = |is_support, tier| {
        let rows = matching(gems, "", Some(&EntryFilter::GemTier { is_support, tier })).rows;
        let names = rows.into_iter().map(|row| gems[row].name.as_str());
        names.collect::<Vec<_>>()
    };
    assert!(tier(true, 2).contains(&"Abiding Hex"));
    assert!(!tier(false, 2).contains(&"Abiding Hex"));
    assert_eq!(tier(true, 0), Vec::<&str>::new());
    // The tiers are in the order of their numbers.
    let labels = filters(gems).into_keys().filter_map(|filter| match filter {
        EntryFilter::GemTier {
            is_support: false, ..
        } => Some(filter.label().into_owned()),
        _ => None,
    });
    assert!(
        labels
            .collect::<Vec<_>>()
            .ends_with(&["Tier 13".to_owned(), "Tier 14".to_owned()])
    );
    Ok(())
}

#[test]
fn the_name_of_a_gem_has_no_placeholder() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let gems = database.entries(DatabaseCategory::Gems);
    assert!(gems.iter().all(|gem| !gem.name.contains('{')));
    let companion = gems.iter().find(|gem| gem.name == "Companion");
    let companion = companion.ok_or("no Companion gem")?;
    let details = database.details(DatabaseCategory::Gems, &companion.name)?;
    let EntryCard::Gem(card) = details.card else {
        return Err("no gem card".into());
    };
    assert_eq!(card.name, "Companion");
    let title = card.preview.tooltip.lines.first().ok_or("no title")?;
    let title: String = title.spans.iter().map(|span| span.text.as_str()).collect();
    assert_eq!(title, "Companion");
    Ok(())
}
