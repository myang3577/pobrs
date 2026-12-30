//! Tests for the modifiers of a cluster jewel with one enchantment, with the real weights.

use std::collections::BTreeMap;

use pob_build::{AffixGroupOption, AffixQuery};

use super::*;

const LARGE: &str = "Large Cluster Jewel";
const JEWELS: [(&str, usize); 3] = [
    ("Small Cluster Jewel", 17),
    ("Medium Cluster Jewel", 21),
    (LARGE, 17),
];

fn card(details: &EntryDetails) -> Result<&ItemText, Box<dyn std::error::Error>> {
    match &details.card {
        EntryCard::Item(item) => Ok(item),
        _ => Err("no item card".into()),
    }
}

/// The name of the enchantment that `details` show.
fn enchantment(details: &EntryDetails) -> Result<&str, Box<dyn std::error::Error>> {
    let [selector] = card(details)?.variants.as_slice() else {
        return Err("not one drop-down".into());
    };
    let mut options = selector.options.iter();
    let shown = options.find(|option| Some(option.id) == selector.selected);
    Ok(&shown.ok_or("nothing is chosen")?.label)
}

/// The jewel `name` in `category` after the search `search`.
fn found(
    database: &Database,
    category: DatabaseCategory,
    name: &str,
    search: &str,
) -> Result<EntryDetails, Box<dyn std::error::Error>> {
    database.details_at(category, name, &VariantChoice::Found(search.to_owned()))
}

/// The weight of the affix of `details` whose only line is `line`.
fn weight(details: &EntryDetails, line: &str) -> Option<u32> {
    let Some(SectionBody::Affixes { lists, .. }) = section(details, "Normal modifiers") else {
        return None;
    };
    let mut tiers = tiers(lists);
    tiers
        .find(|tier| tier.lines == [line])
        .map(|tier| tier.weight)
}

#[test]
fn a_cluster_jewel_has_a_drop_down_with_its_enchantments() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    for (name, count) in JEWELS {
        for category in [DatabaseCategory::Bases, DatabaseCategory::Modifiers] {
            let details = database.details(category, name)?;
            let selector = &card(&details)?.variants[0];
            assert_eq!(selector.label, "Enchantment");
            assert_eq!(selector.options.len(), count + 1, "{name}");
            assert_eq!(selector.options[0].label, "Any");
            assert_eq!(enchantment(&details)?, "Any");
        }
    }
    let other = database.details(DatabaseCategory::Bases, "Cobalt Jewel")?;
    assert_eq!(card(&other)?.variants, []);
    Ok(())
}

#[test]
fn an_enchantment_has_exact_weights_and_odds() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let speed = "Added Small Passive Skills also grant: 3% increased Attack Speed";
    let any = database.details(DatabaseCategory::Modifiers, LARGE)?;
    let raw = card(&any)?.raw.clone();
    let options = card(&any)?.variants[0].options.clone();
    let choose = |label: &str| -> Result<EntryDetails, Box<dyn std::error::Error>> {
        let option = options.iter().find(|option| option.label == label);
        let choice = VariantChoice::Selected {
            raw: raw.clone(),
            slot: pob_build::VariantSlot::Primary,
            variant: option.ok_or("no enchantment")?.id,
        };
        database.details_at(DatabaseCategory::Modifiers, LARGE, &choice)
    };
    let odds = |details: &EntryDetails| OddsChoices::default().odds(&details.sections).total;
    assert_eq!(odds(&any), 0, "the weights depend on the enchantment");
    let attack = choose("Attack Damage")?;
    let fire = choose("Fire Damage")?;
    assert_eq!(
        (weight(&attack, speed), weight(&fire, speed)),
        (Some(250), None)
    );
    for details in [&attack, &fire] {
        let Some(SectionBody::Affixes {
            weight_ranges,
            pool,
            lists,
            ..
        }) = section(details, "Normal modifiers")
        else {
            return Err("no modifiers".into());
        };
        assert!(weight_ranges.is_empty() && *pool == Some(PoolPart::Normal));
        let sum: u32 = tiers(lists).map(|tier| tier.weight).sum();
        assert_eq!(odds(details), sum);
    }
    let lines = card(&fire)?.card.iter().flat_map(|card| &card.lines);
    let lines: Vec<&str> = lines.map(|line| line.text.as_str()).collect();
    let small = "Added Small Passive Skills grant: 12% increased Fire Damage";
    assert_eq!(lines, [small]);
    Ok(())
}

/// The weight of each tier in `groups`, by its ID.
fn weights<'a>(groups: impl IntoIterator<Item = &'a AffixGroupOption>) -> BTreeMap<String, u32> {
    let tiers = groups.into_iter().flat_map(|group| &group.tiers);
    tiers.map(|tier| (tier.id.clone(), tier.weight)).collect()
}

#[test]
fn the_weights_are_those_of_the_craft_window() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let jewels = [
        ("Small Cluster Jewel", "Life"),
        ("Medium Cluster Jewel", "Totem Damage"),
        (LARGE, "Bow Damage"),
    ];
    for (id, (name, skill)) in (1..).zip(jewels) {
        let details = found(&database, DatabaseCategory::Bases, name, skill)?;
        assert_eq!(enchantment(&details)?, skill);
        let Some(SectionBody::Affixes { lists, .. }) = section(&details, "Normal modifiers") else {
            return Err("no modifiers".into());
        };
        let shown = weights(lists.iter().flat_map(|list| &list.groups));
        let item = card(&details)?.card.as_ref().ok_or("no card")?;
        let enchants = item
            .lines
            .iter()
            .map(|line| format!("{{enchant}}{}", line.text));
        let enchants: Vec<String> = enchants.collect();
        let text = format!(
            "Rarity: RARE\nCobalt Seed\n{name}\nItem Level: 84\nImplicits: {}\n{}",
            enchants.len(),
            enchants.join("\n")
        );
        database.session.add_item(&text)?;
        let pool = database
            .session
            .available_item_affixes(id, &AffixQuery::default())?;
        assert_eq!(shown, weights(&pool.groups), "{name}");
    }
    Ok(())
}

#[test]
fn a_search_opens_a_cluster_jewel_at_its_enchantment() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    for category in [DatabaseCategory::Bases, DatabaseCategory::Modifiers] {
        let entries = database.entries(category);
        let shown = |search: &str| -> Result<String, Box<dyn std::error::Error>> {
            let rows = matching(entries, search, None).rows;
            assert!(
                rows.iter().any(|&row| entries[row].name == LARGE),
                "{search} finds the jewel in {category:?}"
            );
            Ok(enchantment(&found(&database, category, LARGE, search)?)?.to_owned())
        };
        assert_eq!(shown("increased fire damage")?, "Fire Damage");
        assert_eq!(shown("Fire Damage")?, "Fire Damage");
        assert_eq!(shown("increased fire damage large")?, "Fire Damage");
        assert_eq!(shown("large cluster jewel")?, "Any");
    }
    // The name of an enchantment is better than a longer name with it.
    let bases = DatabaseCategory::Bases;
    let medium = found(&database, bases, "Medium Cluster Jewel", "damage over time")?;
    assert_eq!(enchantment(&medium)?, "Damage over Time");
    // Each enchantment can have the modifier.
    let modifiers = DatabaseCategory::Modifiers;
    let life = found(&database, modifiers, "Small Cluster Jewel", "maximum life")?;
    assert_eq!(enchantment(&life)?, "Any");
    Ok(())
}

#[test]
fn a_link_keeps_the_enchantment() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let game_data = database.session.lock()?.game_data_shared(Game::Poe1);
    let game_data = game_data.ok_or("no game data")?;
    for (name, _) in JEWELS {
        let jewel = game_data.data.cluster_jewel_by_base(name);
        // The first and the last enchantment and some between them, because all take long.
        for skill in jewel.ok_or("no jewel")?.skills.iter().step_by(4) {
            let base = found(&database, DatabaseCategory::Bases, name, &skill.name)?;
            assert_eq!(enchantment(&base)?, skill.name);
            assert_eq!(link_names(&base, "Odds of its modifiers"), [name]);
            let search = card(&base)?.enchantment_search().ok_or("no search")?;
            let pool = found(&database, DatabaseCategory::Modifiers, name, &search)?;
            assert_eq!(enchantment(&pool)?, skill.name);
        }
    }
    let any = database.details(DatabaseCategory::Bases, LARGE)?;
    assert_eq!(card(&any)?.enchantment_search().as_deref(), Some(""));
    let belt = database.details(DatabaseCategory::Uniques, "Headhunter")?;
    assert_eq!(card(&belt)?.enchantment_search(), None);
    Ok(())
}

#[test]
fn a_notable_affix_shows_the_stats_of_its_passive() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    for (name, _) in JEWELS {
        let details = database.details(DatabaseCategory::Modifiers, name)?;
        let Some(SectionBody::Affixes {
            lists, passives, ..
        }) = section(&details, "Normal modifiers")
        else {
            return Err("no modifiers".into());
        };
        let notables = tiers(lists).filter(|tier| tier.affix_name == "Notable");
        for tier in notables {
            let passive = passives.get(&tier.id).ok_or("no passive")?;
            let line = format!("1 Added Passive Skill is {}", passive.entry.name);
            assert_eq!(tier.lines, [line]);
            assert!(!passive.effects[0].lines.is_empty(), "{passive:?}");
            assert!(database.has(&passive.entry.id), "{passive:?}");
        }
    }
    Ok(())
}
