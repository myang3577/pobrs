//! The cards of the unique items and of the base items.

use super::*;

/// The item card of the entry `name`.
fn item(
    database: &Database,
    category: DatabaseCategory,
    name: &str,
) -> Result<ItemText, Box<dyn std::error::Error>> {
    match database.details(category, name)?.card {
        EntryCard::Item(item) => Ok(*item),
        _ => Err(format!("{name} has no item card").into()),
    }
}

/// The names of the skills that `item` grants.
fn skill_names(item: &ItemText) -> Vec<&str> {
    let skills = item.skills.iter();
    skills.map(|(_, tooltip)| tooltip.name.as_str()).collect()
}

#[test]
fn an_item_shows_each_skill_that_it_grants() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let robe = item(&database, DatabaseCategory::Uniques, "Doedre's Skin")?;
    assert_eq!(
        skill_names(&robe),
        ["Blasphemy", "Summon Doedre's Effigy", "Doedre's Effigy"]
    );
    let belt = item(&database, DatabaseCategory::Uniques, "Headhunter")?;
    assert_eq!(belt.skills, []);

    let database = Database::open(Game::Poe2)?;
    let wand = item(&database, DatabaseCategory::Bases, "Volatile Wand")?;
    assert_eq!(skill_names(&wand), ["Volatile Dead"]);
    let amulet = item(&database, DatabaseCategory::Uniques, "Dreadroar")?;
    assert_eq!(skill_names(&amulet), ["Maul"]);
    Ok(())
}
