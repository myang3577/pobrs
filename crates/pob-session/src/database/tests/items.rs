//! Tests for the things that belong to an item without being on it: the items of a Viscera base,
//! the empowerments of charms, and the affinities.

use pob_data_gen::assets::GameAssetManifest;

use super::*;
use crate::views::skill_views::monsters::{MONSTER_CATEGORIES, monster_category_icon};

/// The headings of the text card of `details`.
fn headings(details: &EntryDetails) -> Vec<Option<&str>> {
    match &details.card {
        EntryCard::Text(blocks) => blocks
            .iter()
            .map(|block| block.heading.as_deref())
            .collect(),
        _ => Vec::new(),
    }
}

#[test]
fn a_viscera_shows_the_modifiers_of_its_items() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let arm = database.details(DatabaseCategory::Bases, "Scorched Arm")?;
    assert_eq!(
        headings(&arm),
        [
            Some("Lesser Scorched Arm"),
            Some("Scorched Arm"),
            Some("Greater Scorched Arm"),
            None
        ]
    );
    assert_eq!(
        text_lines(&arm),
        [
            "(10-15)% chance to Ignite",
            "(20-30)% chance to Ignite",
            "Ignites you inflict deal Damage (10-15)% Faster",
            "Wickerman slot: Arm"
        ]
    );
    // The data has the greater modifier again under the name of the normal item.
    let arm = database.details(DatabaseCategory::Bases, "Warden's Arm")?;
    let more_life = |line: &&&str| line.contains("more Maximum Life");
    assert_eq!(text_lines(&arm).iter().filter(more_life).count(), 1);

    let ignite = found(
        &database,
        DatabaseCategory::Bases,
        "\"Ignites you inflict\"",
    );
    assert!(ignite.contains(&"Scorched Arm"));
    let viscera = database.entries(DatabaseCategory::Bases).iter();
    let mut viscera = viscera.filter(|entry| entry.kind() == Some("Viscera"));
    assert!(viscera.all(|entry| entry.lines.len() > 1 && !entry.detail.is_empty()));
    let mut pools = database.entries(DatabaseCategory::Modifiers).iter();
    assert!(pools.all(|pool| pool.kind() != Some("Viscera")));
    Ok(())
}

#[test]
fn a_charm_shows_its_wildwood_empowerment() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let charms = [
        (
            DatabaseCategory::Bases,
            "Ruby Charm",
            "5% less Fire Damage taken",
        ),
        (
            DatabaseCategory::Uniques,
            "Valako's Roar",
            "Gain a Frenzy Charge every 10 seconds",
        ),
    ];
    for (category, name, line) in charms {
        let charm = database.details(category, name)?;
        let Some(SectionBody::Lines(lines)) = section(&charm, "Wildwood Empowerment") else {
            return Err(format!("{name} has no empowerment").into());
        };
        assert!(lines.iter().any(|known| known == line), "{name}: {lines:?}");
        let granting = link_names(&charm, "Uniques that grant Wildwood Empowerments");
        assert_eq!(granting, ["Pragmatism"]);
        assert!(found(&database, category, line).contains(&name));
    }
    let belt = database.details(DatabaseCategory::Bases, "Heavy Belt")?;
    assert!(section(&belt, "Wildwood Empowerment").is_none());
    Ok(())
}

#[test]
fn an_affinity_shows_the_items_that_each_bonus_needs() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let entries = database.entries(DatabaseCategory::Modifiers);
    let kind = EntryFilter::Kind("Affinity".to_owned());
    let affinities = matching(entries, "", Some(&kind)).rows;
    assert_eq!(affinities.len(), 97);
    let name = |row: Option<&usize>| row.map(|&row| entries[row].name.as_str());
    assert_eq!(name(affinities.first()), Some("Lesser Aegis Affinity"));
    assert_eq!(name(affinities.last()), Some("Greater Wasting Affinity"));
    assert!(
        affinities
            .iter()
            .all(|&row| entries[row].art != EntryArt::None)
    );

    let aegis = database.details(DatabaseCategory::Modifiers, "Lesser Aegis Affinity")?;
    assert_eq!(
        headings(&aegis),
        [Some("Equipped items with Energy Shield modifiers")]
    );
    assert_eq!(
        text_lines(&aegis),
        [
            "1 item: 12% increased maximum Energy Shield",
            "2 items: +50 to maximum Energy Shield",
            "3 items: 8% faster start of Energy Shield Recharge"
        ]
    );
    let uniques = link_names(&aegis, "Uniques with this affinity");
    assert_eq!(uniques, ["Pale Sovereign's Demand"]);

    // The third bonus has no description, and the next ones keep their number of items.
    let monument = database.details(DatabaseCategory::Modifiers, "Moderate Monument Affinity")?;
    let lines = text_lines(&monument);
    assert_eq!(lines.len(), 4);
    assert!(lines[2].starts_with("4 items: "));

    let search = "\"maximum number of Summoned Totems which use Attacks\"";
    let totems = found(&database, DatabaseCategory::Modifiers, search);
    assert!(totems.contains(&"Moderate Monument Affinity"));
    Ok(())
}

/// The effect of `name` in the section `title` of the unique `unique`, and the number of effects.
fn listed(
    database: &Database,
    unique: &str,
    title: &str,
    name: &str,
) -> Result<(Vec<String>, usize), Box<dyn std::error::Error>> {
    let details = database.details(DatabaseCategory::Uniques, unique)?;
    assert!(links(&details).all(|link| database.has(&link.id)));
    let Some(SectionBody::Effects { groups, .. }) = section(&details, title) else {
        return Err(format!("{unique} lists nothing").into());
    };
    let rows = groups.iter().flat_map(|group| &group.rows);
    let effect = rows.clone().find(|row| row.entry.name == name);
    let effect = effect.ok_or("no effect")?;
    let lines = effect.effects.iter().flat_map(|block| block.lines.clone());
    Ok((lines.collect(), rows.count()))
}

#[test]
fn a_unique_lists_the_effects_that_its_text_only_names() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let charms = "Wildwood Empowerment of each charm";
    let (lines, count) = listed(&database, "Pragmatism", charms, "Ruby Charm")?;
    let expected = ["+20% to Fire Resistance", "5% less Fire Damage taken"];
    assert_eq!(
        (lines.as_slice(), count),
        (&expected.map(str::to_owned)[..], 25)
    );
    let affinity = "Lesser Aegis Affinity";
    let (lines, count) = listed(&database, "Pale Sovereign's Demand", "Affinities", affinity)?;
    assert_eq!((lines.len(), count), (3, 97));
    Ok(())
}

/// The base of these uniques is not the same in each version.
#[test]
fn a_unique_with_several_bases_does_not_show_them_as_modifiers() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    for name in ["Pragmatism", "Killjoy", "Umbilicus Immortalis"] {
        let details = database.details(DatabaseCategory::Uniques, name)?;
        let EntryCard::Item(item) = &details.card else {
            return Err("not an item".into());
        };
        assert!(!item.base_lines.is_empty(), "{name}");
        let card = item.card.as_ref().ok_or("no values")?;
        assert!(!card.lines.is_empty(), "{name}");
        let mut bases = item.base_lines.iter();
        assert!(
            bases.all(|base| !card.lines.iter().any(|line| base.ends_with(&line.text))),
            "{name}"
        );
    }
    Ok(())
}

/// The groups of the base items, each with the names of its bases.
fn base_groups(database: &Database) -> Vec<(&str, Vec<&str>)> {
    let bases = database.entries(DatabaseCategory::Bases);
    let groups = bases.chunk_by(|a, b| a.group == b.group);
    groups
        .map(|group| {
            let names = group.iter().map(|entry| entry.name.as_str());
            (group[0].group.as_deref().unwrap_or(""), names.collect())
        })
        .collect()
}

#[test]
fn the_base_items_are_in_groups_with_the_best_base_first() -> TestResult {
    let poe1 = Database::open(Game::Poe1)?;
    let groups = base_groups(&poe1);
    let titles: Vec<&str> = groups.iter().map(|(title, _)| *title).collect();
    let unique: HashSet<&str> = titles.iter().copied().collect();
    assert_eq!(titles.len(), unique.len(), "a group is in one place");
    assert!(!titles.contains(&""));
    let boots = titles.iter().filter(|title| title.starts_with("Boots"));
    assert_eq!(
        boots.copied().collect::<Vec<_>>(),
        [
            "Boots (Armour)",
            "Boots (Evasion)",
            "Boots (Energy Shield)",
            "Boots (Armour/Evasion)",
            "Boots (Armour/Energy Shield)",
            "Boots (Evasion/Energy Shield)",
            "Boots (Ward)",
            "Boots",
        ]
    );
    let best = |groups: &[(&str, Vec<&str>)], title: &str| {
        let group = groups.iter().find(|(name, _)| *name == title);
        group.map(|(_, names)| names[..2].join(", "))
    };
    let assert_best = |groups: &[(&str, Vec<&str>)], title: &str, names: &str| {
        assert_eq!(best(groups, title).as_deref(), Some(names), "{title}");
    };
    assert_best(
        &groups,
        "Body Armour (Energy Shield)",
        "Twilight Regalia, Nightweave Robe",
    );
    assert_best(&groups, "Boots (Ward)", "Runic Sabatons, Runic Sollerets");
    // The damage for each second and not the level compares the weapons.
    assert_best(&groups, "Two Handed Axe", "Karui Chopper, Vaal Axe");
    assert_best(
        &groups,
        "Flask (Life)",
        "Eternal Life Flask, Divine Life Flask",
    );

    let poe2 = Database::open(Game::Poe2)?;
    assert_best(
        &base_groups(&poe2),
        "Helmet (Armour/Evasion)",
        "Gladiatorial Helm, Champion Helm",
    );
    Ok(())
}

#[test]
fn a_base_item_shows_the_numbers_that_compare_it() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let detail = |name: &str| {
        let mut bases = database.entries(DatabaseCategory::Bases).iter();
        let base = bases.find(|entry| entry.name == name);
        base.map(|entry| entry.detail.as_str())
    };
    assert_eq!(
        detail("Conquest Lamellar"),
        Some("Level 84, Armour 831, Evasion 831")
    );
    assert_eq!(detail("Karui Chopper"), Some("Level 58, DPS 163"));
    assert_eq!(detail("Leather Belt"), Some("Level 8"));
    Ok(())
}

/// The name of an icon can change when the art is exported again.
#[test]
fn each_type_of_monster_has_an_icon() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let path = development_data_dir().join(format!("assets/{game}/manifest.json"));
        let manifest: GameAssetManifest = serde_json::from_str(&std::fs::read_to_string(path)?)?;
        for category in MONSTER_CATEGORIES {
            let icon = monster_category_icon(game, *category);
            assert!(manifest.ui_icons.contains_key(icon), "{game}: {icon}");
        }
    }
    Ok(())
}
