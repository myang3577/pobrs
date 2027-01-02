//! Tests of the entries from the reference data.

use pob_data_gen::reference::ReferenceCategory;

use super::*;

const CURRENCY: DatabaseCategory = DatabaseCategory::Reference(ReferenceCategory::Currency);
const FRAGMENTS: DatabaseCategory = DatabaseCategory::Reference(ReferenceCategory::Fragments);

#[test]
fn an_essence_shows_what_it_does_and_its_modifiers() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let name = "Screaming Essence of Woe";
    let details = database.details_at(CURRENCY, name, &newest())?;
    let EntryCard::Text(blocks) = &details.card else {
        return Err("an essence has a text card".into());
    };
    let lines: Vec<&str> = blocks
        .iter()
        .flat_map(|block| &block.lines)
        .map(String::as_str)
        .collect();
    assert!(lines.contains(&"Stack size: 10"), "{lines:?}");
    let Some(SectionBody::Table(table)) = section(&details, "Guaranteed modifiers") else {
        return Err("an essence has a table".into());
    };
    let helmet = table.rows.iter().find(|row| row[0] == "Helmet");
    let helmet = helmet.and_then(|row| row.last()).map(String::as_str);
    assert_eq!(helmet, Some("+(39-45) to maximum Energy Shield"));
    // The search finds the essence by its modifiers.
    let found = found(&database, CURRENCY, "bow skills essence");
    assert!(found.contains(&name), "{found:?}");
    Ok(())
}

#[test]
fn the_scarabs_come_after_the_current_fragments() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let fragments = database.entries(FRAGMENTS);
    let scarabs = Some("Scarabs (legacy)");
    let first = fragments
        .iter()
        .position(|entry| entry.group.as_deref() == scarabs);
    let first = first.ok_or("no scarabs")?;
    assert!(first > 0);
    assert!(
        fragments[first..]
            .iter()
            .all(|entry| entry.group.as_deref() == scarabs)
    );
    Ok(())
}

#[test]
fn a_crafting_option_has_no_wiki_page_and_a_card_has_one() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    for (category, has_page) in [
        (ReferenceCategory::CraftingBench, false),
        (ReferenceCategory::BeastRecipes, false),
        (ReferenceCategory::DivinationCards, true),
        (ReferenceCategory::Maps, true),
        (ReferenceCategory::Areas, true),
    ] {
        let category = DatabaseCategory::Reference(category);
        for entry in database.entries(category) {
            let pages = wiki::entry_pages(Game::Poe1, category, entry);
            assert_eq!(!pages.is_empty(), has_page, "{entry:?}");
        }
    }
    Ok(())
}

#[test]
fn a_recipe_says_what_it_does_and_which_beasts_it_needs() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let recipes = DatabaseCategory::Reference(ReferenceCategory::BeastRecipes);
    let mut recipes = database.entries(recipes).iter();
    let gloves = recipes.find(|entry| entry.name == "Gloves");
    let detail = gloves.map(|entry| entry.detail.as_str());
    assert_eq!(detail, Some("Fenumal Widow · Create a Unique"));
    Ok(())
}

#[test]
fn a_monster_that_no_player_can_raise_shows_its_values() -> TestResult {
    for (game, name) in [(Game::Poe1, "Hillock"), (Game::Poe2, "The Bloated Miller")] {
        let database = Database::open(game)?;
        let monsters = database.entries(DatabaseCategory::Monsters);
        let spectre = EntryFilter::Kind("Spectre".to_owned());
        let spectres = monsters
            .iter()
            .filter(|entry| entry.filters.contains(&spectre));
        assert!((1..monsters.len()).contains(&spectres.count()));
        let boss = monsters.iter().find(|entry| entry.name == name);
        let boss = boss.ok_or_else(|| format!("no {name}"))?;
        assert!(!boss.filters.contains(&spectre));
        assert!(matches!(boss.art, EntryArt::Kind(_)), "{boss:?}");
        let details = database.details(DatabaseCategory::Monsters, name)?;
        assert!(section(&details, "Boss of").is_some(), "{details:?}");
    }
    Ok(())
}

#[test]
fn each_monster_shows_once() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let database = Database::open(game)?;
        let monsters = database.entries(DatabaseCategory::Monsters);
        let mut keys: Vec<_> = monsters.iter().map(|entry| &entry.key).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), monsters.len(), "{game}");
    }
    Ok(())
}

#[test]
fn a_spectre_that_is_also_a_boss_shows_where() -> TestResult {
    for (game, name) in [(Game::Poe1, "Captain Arteri"), (Game::Poe2, "The Devourer")] {
        let database = Database::open(game)?;
        let monsters = database.entries(DatabaseCategory::Monsters);
        let spectre = EntryFilter::Kind("Spectre".to_owned());
        let boss = monsters.iter().find(|entry| entry.name == name);
        let boss = boss.ok_or_else(|| format!("no {name}"))?;
        assert!(boss.filters.contains(&spectre));
        let details = database.details(DatabaseCategory::Monsters, name)?;
        for title in ["As a Spectre", "Boss of", "As a boss"] {
            assert!(section(&details, title).is_some(), "{title}: {details:?}");
        }
    }
    Ok(())
}

#[test]
fn the_entries_about_leagues_and_collections_show_their_values() -> TestResult {
    for (game, category, name, title) in [
        (
            Game::Poe1,
            ReferenceCategory::Heist,
            "Karst, the Lockpick",
            "Jobs",
        ),
        (
            Game::Poe1,
            ReferenceCategory::Mercenaries,
            "Bastion",
            "Skills",
        ),
        (
            Game::Poe1,
            ReferenceCategory::Achievements,
            "Beginner's Basics",
            "Parts",
        ),
        (
            Game::Poe2,
            ReferenceCategory::Expedition,
            "Exalted Orb",
            "Recipes",
        ),
    ] {
        let category = DatabaseCategory::Reference(category);
        let details = Database::open(game)?.details(category, name)?;
        assert!(section(&details, title).is_some(), "{name}: {details:?}");
    }
    let database = Database::open(Game::Poe1)?;
    let rooms = DatabaseCategory::Reference(ReferenceCategory::TempleRooms);
    let details = database.details(rooms, "Corruption Chamber")?;
    let EntryCard::Text(blocks) = &details.card else {
        return Err("a room has a text card".into());
    };
    let lines: Vec<_> = blocks.iter().flat_map(|block| &block.lines).collect();
    let upgrade = "Upgrades to: Catalyst of Corruption";
    assert!(lines.iter().any(|line| *line == upgrade), "{lines:?}");
    Ok(())
}
