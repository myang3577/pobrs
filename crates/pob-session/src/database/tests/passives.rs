//! Tests for what a passive makes available: its options, other passives, and Bonded modifiers.

use super::*;

const PASSIVES: DatabaseCategory = DatabaseCategory::Passives;

/// The groups of the section `title` of the passive `name`.
fn groups(
    database: &Database,
    name: &str,
    title: &str,
) -> Result<Vec<EffectGroup>, Box<dyn std::error::Error>> {
    let details = database.details(PASSIVES, name)?;
    for link in links(&details) {
        assert!(database.has(&link.id), "{name} links to {link:?}");
    }
    match section(&details, title) {
        Some(SectionBody::Effects { groups, .. }) => Ok(groups.clone()),
        _ => Err(format!("{name} has no list {title}").into()),
    }
}

/// The names of the entries of `group`.
fn names(group: &EffectGroup) -> Vec<&str> {
    let rows = group.rows.iter();
    rows.map(|row| row.entry.name.as_str()).collect()
}

/// The options on the card of the passive `name`, and the skills beside the card.
fn options(
    database: &Database,
    name: &str,
) -> Result<(Vec<String>, Vec<String>), Box<dyn std::error::Error>> {
    let EntryCard::Passive(card) = database.details(PASSIVES, name)?.card else {
        return Err(format!("{name} has no passive card").into());
    };
    let Some(NodeChoice::Variant { variants }) = card.node.choice else {
        return Err(format!("{name} has no options").into());
    };
    let skills = card.skills.into_iter().map(|(_, tooltip)| tooltip.name);
    let options = variants.into_iter().map(|variant| variant.name);
    Ok((options.collect(), skills.collect()))
}

#[test]
fn a_passive_with_options_shows_each_option_and_its_skill() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let (names, skills) = options(&database, "Lessons in War")?;
    assert_eq!(names, ["Redblade", "Mutewind", "Brinerot"]);
    let expected = [
        "Forge of the Molten One",
        "Tempest of the Snowy Peaks",
        "Conduit of the Stormy Seas",
    ];
    assert_eq!(skills, expected);
    // Both options repeat the skill that the passive grants.
    let (names, skills) = options(&database, "Into the Shadows")?;
    assert_eq!(names, ["Veil of Night", "Elusive Shade"]);
    assert_eq!(skills.len(), 1);

    let game_data = database.game_data()?;
    let mut nodes = game_data.tree.nodes.iter();
    let without_entry = nodes.find(|node| {
        let is_choice = !node.variants.is_empty() || node.multiple_choice;
        let mut entries = database.entries(PASSIVES).iter();
        is_choice && !entries.any(|entry| entry.key == node.id.to_string())
    });
    assert_eq!(without_entry, None);
    Ok(())
}

#[test]
fn a_search_finds_a_passive_by_its_options() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    assert_eq!(
        found(&database, PASSIVES, "covenant of ghorr"),
        ["Infernal Covenant"]
    );
    assert_eq!(
        found(&database, PASSIVES, "far shot"),
        ["Projectile Proximity Specialisation"]
    );
    // The list of another passive is not in the search.
    let oracle = found(&database, PASSIVES, "unquenchable iron");
    assert_eq!(oracle, ["Unquenchable Iron"]);
    Ok(())
}

#[test]
fn a_passive_with_a_choice_between_passives_lists_them() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let combat = groups(&database, "Traditions of Combat", "Options")?;
    assert_eq!(
        names(&combat[0]),
        ["Karui Artefacts", "Maraketh Artefacts", "Vaal Artefacts"]
    );
    assert!(
        combat[0].rows[0].effects[0]
            .lines
            .contains(&"+200 to maximum Life".to_owned())
    );
    let seeker = groups(&database, "Path Seeker", "Options")?;
    let expected = ["Path of the Sorceress", "Path of the Warrior"];
    assert_eq!(names(&seeker[0]), expected);
    Ok(())
}

#[test]
fn a_passive_lists_what_each_option_unlocks() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let warbands = groups(&database, "Lessons in War", "Passives of each option")?;
    let shown: Vec<_> = warbands
        .iter()
        .map(|group| (group.title.as_str(), group.rows.len()))
        .collect();
    assert_eq!(shown, [("Redblade", 4), ("Mutewind", 4), ("Brinerot", 4)]);
    let details = database.details(PASSIVES, "Deadly Current")?;
    let needed = link_names(&details, "Unlocked by");
    assert_eq!(needed, ["Lessons in War: Brinerot"]);
    Ok(())
}

#[test]
fn the_unseen_path_lists_the_passives_that_it_unlocks() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let unlocks = groups(&database, "The Unseen Path", "Unlocks")?;
    let titles: Vec<&str> = unlocks.iter().map(|group| group.title.as_str()).collect();
    assert_eq!(titles, ["Notables", "Small passives"]);
    assert_eq!(unlocks[0].rows.len(), 42);
    let details = database.details(PASSIVES, "Forbidden Path")?;
    assert_eq!(link_names(&details, "Unlocked by"), ["The Unseen Path"]);
    Ok(())
}

#[test]
fn a_passive_that_the_tree_also_has_without_a_condition_needs_no_other_passive() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let name = "Movement Speed while Stealthed";
    let unlocks = groups(&database, "Oath of the Brotherhood", "Unlocks")?;
    assert!(unlocks.iter().any(|group| names(group).contains(&name)));
    let details = database.details(PASSIVES, name)?;
    assert_eq!(details.sections, []);
    Ok(())
}

#[test]
fn a_passive_that_needs_more_than_one_passive_names_all_of_them() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let details = database.details(PASSIVES, "Vial of Tainted Blood")?;
    assert_eq!(
        link_names(&details, "Unlocked by all of"),
        ["Readied Recovery", "Vial of Blood"]
    );
    let unlocks = groups(&database, "Vial of Blood", "Unlocks")?;
    let heading = unlocks[0].rows[0].effects[0].heading.as_deref();
    assert_eq!(heading, Some("Also needs Readied Recovery"));
    Ok(())
}

#[test]
fn wisdom_of_the_maji_lists_the_bonded_modifiers_of_each_rune() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let title = "Bonded modifiers of each rune and idol";
    let bonded = groups(&database, "Wisdom of the Maji", title)?;
    let titles: Vec<&str> = bonded.iter().map(|group| group.title.as_str()).collect();
    assert_eq!(titles, ["Runes", "Idols", "Legacy runes"]);
    let game_data = database.game_data()?;
    let runes = game_data.data.runes.iter();
    let with_bonded = runes.filter(|rune| rune.slots.iter().any(|slot| !slot.bonded.is_empty()));
    let listed: usize = bonded.iter().map(|group| group.rows.len()).sum();
    assert_eq!(listed, with_bonded.count());

    let mut runes = bonded[0].rows.iter();
    let desert = runes.find(|row| row.entry.name == "Desert Rune");
    let block = |heading: &str, lines: &[&str]| TextBlock {
        heading: Some(heading.to_owned()),
        lines: lines.iter().map(|&line| line.to_owned()).collect(),
    };
    let expected = [
        block("Weapon, Wand, Staff", &["30% increased Ignite Magnitude"]),
        block("Armour", &["+20 to maximum Life", "+20 to maximum Mana"]),
    ];
    assert_eq!(desert.ok_or("no Desert Rune")?.effects, expected);
    Ok(())
}
