//! Tests for what a Timeless Jewel does to passives.

use pob_data_gen::game_data::{GameDataBundle, LegionNodeDef, TIMELESS_ADDITIONS};

use super::*;

/// The titles of the sections of `details` with conquered passives, and their numbers of rows.
fn titles(details: &EntryDetails) -> Vec<(&str, usize)> {
    let sections = details.sections.iter();
    sections
        .filter_map(|section| match &section.body {
            SectionBody::Conquered(rows) => Some((section.title.as_str(), rows.len())),
            _ => None,
        })
        .collect()
}

fn rows<'a>(details: &'a EntryDetails, title: &str) -> &'a [ConqueredPassive] {
    match section(details, title) {
        Some(SectionBody::Conquered(rows)) => rows,
        _ => &[],
    }
}

/// The names of the keystones in `details` with their notes.
fn keystones(details: &EntryDetails) -> Vec<(&str, &str)> {
    let rows = rows(details, "Keystones").iter();
    rows.filter_map(|row| Some((row.name.as_deref()?, row.note.as_deref()?)))
        .collect()
}

#[test]
fn a_poe1_timeless_jewel_shows_what_it_does_to_each_kind_of_passive() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let small = "New small passives";
    let bonuses = "Bonuses for notables";
    let vaal_bonuses = "Bonuses of Might of the Vaal and Legacy of the Vaal";
    let expected: [(&str, &[(&str, usize)]); 11] = [
        (
            "Glorious Vanity",
            &[
                ("Keystones", 4),
                ("New notables", 36),
                (small, 38),
                (vaal_bonuses, 38),
            ],
        ),
        (
            "Lethal Pride",
            &[("Keystones", 4), (bonuses, 25), ("Small passives", 2)],
        ),
        (
            "Brutal Restraint",
            &[("Keystones", 4), (bonuses, 25), ("Small passives", 2)],
        ),
        (
            "Militant Faith",
            &[
                ("Keystones", 4),
                ("New notables", 14),
                (bonuses, 1),
                ("Small passives", 2),
            ],
        ),
        (
            "Elegant Hubris",
            &[
                ("Keystones", 4),
                ("New notables", 45),
                ("Small passives", 1),
            ],
        ),
        (
            "Heroic Tragedy",
            &[
                ("Keystones", 3),
                ("New notables", 24),
                ("Small passives", 2),
            ],
        ),
        (
            "Festering Vengeance",
            &[("Keystones", 1), (bonuses, 52), (small, 39)],
        ),
        (
            "Extinguishing Grasp",
            &[("Keystones", 1), (bonuses, 44), (small, 38)],
        ),
        (
            "Baleful Dominion",
            &[("Keystones", 1), (bonuses, 42), (small, 36)],
        ),
        (
            "Destructive Aspiration",
            &[("Keystones", 1), (bonuses, 28), (small, 35)],
        ),
        (
            "Reclaimed Malevolence",
            &[("New ascendancy notables", 4), (bonuses, 75), (small, 43)],
        ),
    ];
    for (name, sections) in expected {
        let details = database.details(DatabaseCategory::Uniques, name)?;
        assert_eq!(titles(&details), sections, "{name}");
    }
    let headhunter = database.details(DatabaseCategory::Uniques, "Headhunter")?;
    assert_eq!(titles(&headhunter), []);
    Ok(())
}

#[test]
fn a_timeless_jewel_names_its_conquerors_and_the_change_of_the_small_passives() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let vanity = database.details(DatabaseCategory::Uniques, "Glorious Vanity")?;
    assert_eq!(
        keystones(&vanity),
        [
            ("Corrupted Soul", "Doryani"),
            ("Divine Flesh", "Xibaqua"),
            ("Immortal Ambition", "Mazcotl"),
            ("Eternal Youth", "Zerphi, old version"),
        ]
    );
    let hex = rows(&vanity, "New notables").first().ok_or("no notable")?;
    assert_eq!(hex.name.as_deref(), Some("Ancient Hex"));
    assert_eq!(hex.lines[0], "(4-6)% increased Effect of your Curses");
    let faith = database.details(DatabaseCategory::Uniques, "Militant Faith")?;
    let small = rows(&faith, "Small passives").iter();
    let small: Vec<_> = small
        .map(|row| (row.note.as_deref(), row.lines.join(", ")))
        .collect();
    assert_eq!(
        small,
        [
            (Some("Become Devotion"), "+10 to Devotion".to_owned()),
            (Some("Added to their stats"), "+5 to Devotion".to_owned())
        ]
    );
    Ok(())
}

#[test]
fn a_poe2_timeless_jewel_shows_what_it_does_to_each_kind_of_passive() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let tragedy = database.details(DatabaseCategory::Uniques, "Heroic Tragedy")?;
    assert_eq!(titles(&tragedy), [("Keystones", 3), ("New notables", 37)]);
    assert_eq!(
        keystones(&tragedy),
        [
            ("Black Scythe Training", "Vorana"),
            ("Circular Teachings", "Medved"),
            ("Knightly Tenets", "Olroth"),
        ]
    );
    let hate = database.details(DatabaseCategory::Uniques, "Undying Hate")?;
    assert_eq!(
        titles(&hate),
        [
            ("Keystones", 5),
            ("New notables", 30),
            ("Small passives", 2)
        ]
    );
    assert!(keystones(&hate).contains(&("Sacrifice of Loyalty", "Kulemak")));
    Ok(())
}

#[test]
fn a_search_finds_a_timeless_jewel_by_the_passives_that_it_gives() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let entries = database.entries(DatabaseCategory::Uniques);
    let found = |search: &str| -> Vec<&str> {
        let rows = matching(entries, search, None).rows.into_iter();
        rows.map(|row| entries[row].name.as_str()).collect()
    };
    for (search, jewel) in [
        ("\"Glancing Blows\"", "Lethal Pride"),
        ("\"Baleful Augmentation\"", "Elegant Hubris"),
        ("\"at least 150 Devotion\"", "Militant Faith"),
        ("\"Weighted Exchange\"", "Extinguishing Grasp"),
    ] {
        let found = found(search);
        assert!(found.contains(&jewel), "{search}: {found:?}");
    }

    // The keystone of a conqueror still selects its variant.
    let vanity = entries.iter().find(|entry| entry.name == "Glorious Vanity");
    let id = EntryId {
        category: DatabaseCategory::Uniques,
        key: vanity.ok_or("no Glorious Vanity")?.key.clone(),
    };
    let choice = VariantChoice::Found("Eternal Youth".to_owned());
    let details = database
        .session
        .database_details(Game::Poe1, &id, &choice)?;
    let EntryCard::Item(item) = details.ok_or("no details")?.card else {
        return Err("Glorious Vanity has no item card".into());
    };
    let text = format!("{:?}", item.card);
    assert!(text.contains("Zerphi"), "{text}");
    Ok(())
}

/// Checks that `details` have the passive that a seed gives for `def`.
fn check_given(details: &EntryDetails, def: &LegionNodeDef, is_replacement: bool) {
    let sections = titles(details).into_iter();
    let mut given = sections.flat_map(|(title, _)| rows(details, title));
    let has = given.any(|row| {
        if is_replacement {
            row.name.as_deref() == Some(def.name.trim())
        } else {
            row.lines == def.stat_lines
        }
    });
    assert!(has, "{} is in the entry", def.id);
}

/// The Legion passive with the ID `id` of a lookup table, and whether it replaces a passive.
fn legion_passive(data: &GameDataBundle, id: u32) -> Option<(&LegionNodeDef, bool)> {
    match id.checked_sub(TIMELESS_ADDITIONS) {
        Some(index) => Some((data.legion.nodes.get(index as usize)?, true)),
        None => Some((data.legion.additions.get(id as usize)?, false)),
    }
}

/// The seeds of the finder of the Tree page give only passives that the entry of their jewel has.
#[test]
fn a_legion_jewel_has_each_passive_of_its_seeds() -> TestResult {
    const CHAMPION_OF_THE_CAUSE: u32 = 33_718;
    let database = Database::open(Game::Poe1)?;
    let game_data = database.game_data()?;
    let data = &game_data.data;
    let details = |name: &str| database.details(DatabaseCategory::Uniques, name);
    let legion = [
        "Glorious Vanity",
        "Lethal Pride",
        "Brutal Restraint",
        "Militant Faith",
        "Elegant Hubris",
        "Heroic Tragedy",
    ];
    for (jewel_type, name) in (1..).zip(legion) {
        let details = details(name)?;
        let lut = data.legion_lut(jewel_type)?;
        let entries = data.timeless_node_lookups(&lut, CHAMPION_OF_THE_CAUSE);
        let ids = entries.iter().flat_map(|entry| {
            // The rolls of Glorious Vanity follow its ids.
            let ids = match (jewel_type, entry.len()) {
                (1, 2 | 3) => 1,
                (1, len) => len / 2,
                (_, len) => len,
            };
            entry.iter().take(ids).copied()
        });
        let ids: HashSet<u32> = ids.collect();
        assert!(ids.len() > 10 || jewel_type == 4, "{name}: {}", ids.len());
        for id in ids {
            let (def, is_replacement) = legion_passive(data, id).ok_or("no Legion passive")?;
            check_given(&details, def, is_replacement);
        }
    }
    Ok(())
}

/// Checks that the entry of each of `jewels`, a jewel type with its name, has each passive that a
/// sample of its seeds gives. A test takes few of them, because a table takes a second to load.
fn check_abyss_seeds(jewels: &[(u8, &str)]) -> TestResult {
    const LARGE_SOCKET: u32 = 2491;
    let database = Database::open(Game::Poe1)?;
    let game_data = database.game_data()?;
    let data = &game_data.data;
    let every: Vec<u32> = game_data.tree.nodes.iter().map(|node| node.id).collect();
    for &(jewel_type, name) in jewels {
        let details = database.details(DatabaseCategory::Uniques, name)?;
        let lut = data.abyss_lut(jewel_type)?;
        let (first, last, step) = lut.seed_range();
        let mut count = 0;
        for seed in (first..=last).step_by(step as usize * 400) {
            let passives = lut.lookup(&data.timeless_index, seed, LARGE_SOCKET, &every);
            for part in passives.values().flatten() {
                let (def, is_replacement) =
                    part.resolve(&data.legion).ok_or("no Legion passive")?;
                check_given(&details, def, is_replacement);
                count += 1;
            }
        }
        assert!(count > 100, "{name}: {count}");
    }
    Ok(())
}

#[test]
fn the_jewels_of_tecrod_and_ulaman_have_each_passive_of_their_seeds() -> TestResult {
    check_abyss_seeds(&[(7, "Festering Vengeance"), (8, "Extinguishing Grasp")])
}

#[test]
fn the_jewels_of_kurgal_and_amanamu_have_each_passive_of_their_seeds() -> TestResult {
    check_abyss_seeds(&[(9, "Baleful Dominion"), (10, "Destructive Aspiration")])
}

#[test]
fn the_jewel_of_zorath_has_each_passive_of_its_seeds() -> TestResult {
    check_abyss_seeds(&[(11, "Reclaimed Malevolence")])
}
