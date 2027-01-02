//! Tests for the odds of the modifiers, with the real weights.

use pob_build::AffixGroupOption;
use pob_data_gen::game_data::{AffixSource, SpawnWeightClass, SpawnWeights};

use super::*;

/// The section and the position of the affix of `details` whose label contains `text`.
fn affix(details: &EntryDetails, title: &str, text: &str) -> Option<AffixId> {
    let index = details.sections.iter().position(|it| it.title == title)?;
    let SectionBody::Affixes { lists, .. } = &details.sections[index].body else {
        return None;
    };
    let mut groups = lists.iter().flat_map(|list| &list.groups);
    let position = groups.position(|group| group.display_label.contains(text))?;
    Some((index, position))
}

fn boots() -> Result<EntryDetails, Box<dyn std::error::Error>> {
    Database::open(Game::Poe1)?.details(DatabaseCategory::Modifiers, "Boots (Armour)")
}

#[test]
fn the_odds_come_from_the_weights_that_can_roll() -> TestResult {
    let boots = boots()?;
    let sections = &boots.sections;
    let normal = "Normal modifiers";
    let life = affix(&boots, normal, "+(115-129) to maximum Life").ok_or("no life")?;
    let strength = affix(&boots, normal, "to Strength").ok_or("no strength")?;
    let mut choices = OddsChoices::default();
    let odds = choices.odds(sections);
    assert_eq!((odds.wanted, odds.total), (0, 95_600));
    assert_eq!(odds.tries(), None);

    // The three best tiers.
    choices.toggle_wanted(sections, life, 2);
    let odds = choices.odds(sections);
    assert_eq!((odds.wanted, odds.total), (3000, 95_600));
    assert_eq!(odds.tries(), Some(73.));

    choices.toggle_blocked(strength);
    assert_eq!(choices.odds(sections).total, 86_600);
    choices.slot = OpenSlot::Prefix;
    assert_eq!(choices.odds(sections).total, 39_000);
    choices.slot = OpenSlot::Suffix;
    assert_eq!(choices.odds(sections).wanted, 0);

    // The best tier of the life needs level 54.
    choices.slot = OpenSlot::Any;
    choices.item_level = 53;
    assert_eq!(choices.odds(sections).wanted, 2000);

    choices.toggle_blocked(life);
    assert_eq!(choices.wanted_tier(life), None);
    choices.clear();
    assert!(choices.is_empty() && choices.item_level == 53);
    Ok(())
}

#[test]
fn a_wanted_influence_modifier_adds_its_influence() -> TestResult {
    let boots = boots()?;
    let sections = &boots.sections;
    let shaper = affix(&boots, "Shaper", "Unaffected by Burning Ground").ok_or("no Shaper")?;
    let elder = affix(&boots, "Elder", "Unaffected by Shocked Ground").ok_or("no Elder")?;
    let hunter = affix(&boots, "Hunter", "Projectiles Pierce").ok_or("no Hunter")?;
    let mut choices = OddsChoices::default();
    // The chance of a modifier is the one on an item with its influence.
    let with_shaper = choices.total_for(sections, shaper.0);
    assert_eq!(
        with_shaper,
        95_600 + 7800,
        "the elevated modifiers do not roll"
    );
    choices.toggle_wanted(sections, shaper, 0);
    assert_eq!(choices.odds(sections).total, with_shaper);
    choices.toggle_wanted(sections, elder, 0);
    choices.toggle_influence(hunter.0);
    let influences = [shaper, elder, hunter].map(|id| choices.has_influence(id.0));
    assert_eq!(
        influences,
        [false, true, true],
        "an item has two influences"
    );
    assert_eq!(choices.odds(sections).wanted, 800);
    Ok(())
}

#[test]
fn the_likely_modifiers_come_first() -> TestResult {
    let boots = boots()?;
    let Some(SectionBody::Affixes { lists, .. }) = section(&boots, "Shaper") else {
        return Err("no Shaper modifiers".into());
    };
    for list in lists {
        let weight = |group: &AffixGroupOption| group.tiers.iter().map(|tier| tier.weight).sum();
        let weights: Vec<u32> = list.groups.iter().map(weight).collect();
        assert!(weights.is_sorted_by(|a, b| a >= b), "{weights:?}");
    }
    Ok(())
}

#[test]
fn only_a_pool_with_known_weights_has_odds() -> TestResult {
    let has_odds = |details: &EntryDetails| {
        let mut sections = details.sections.iter();
        sections.any(|it| matches!(it.body, SectionBody::Affixes { pool: Some(_), .. }))
    };
    let database = Database::open(Game::Poe1)?;
    let greaves = database.details(DatabaseCategory::Bases, "Titan Greaves")?;
    assert_eq!(
        link_names(&greaves, "Odds of its modifiers"),
        ["Boots (Armour)"]
    );
    let cluster = database.details(DatabaseCategory::Bases, "Large Cluster Jewel")?;
    assert!(!has_odds(&cluster), "its weights depend on its skill");
    let database = Database::open(Game::Poe2)?;
    let belt = database.details(DatabaseCategory::Bases, "Heavy Belt")?;
    assert!(!has_odds(&belt), "not all of its weights are known");
    let bow = database.details(DatabaseCategory::Modifiers, "Bow")?;
    assert!(has_odds(&bow));
    Ok(())
}

/// The `PoE` 2 data with the weight 500 for each modifier of the belts, without those whose ID
/// starts with `unknown`.
fn belts_with_weights(unknown: &str) -> Result<Database, Box<dyn std::error::Error>> {
    let database = Database::open(Game::Poe2)?;
    let mut game_data = GameData::load_from_dir(Game::Poe2, &development_data_dir())?;
    let data = &mut game_data.data;
    let belts = data.bases.iter().filter(|base| base.item_type == "Belt");
    let bases = belts.filter_map(|base| base.base_id.clone()).collect();
    let affixes = data.item_affixes.iter();
    let affixes = affixes.filter(|affix| affix.source == AffixSource::Explicit);
    let known = affixes.filter(|affix| unknown.is_empty() || !affix.id.starts_with(unknown));
    data.spawn_weights = Some(SpawnWeights {
        patch: "1.0".to_owned(),
        classes: vec![SpawnWeightClass {
            bases,
            weights: known.map(|affix| (affix.id.clone(), 500)).collect(),
        }],
    });
    database.session.lock()?.load_game_data(game_data);
    Ok(database)
}

#[test]
fn estimated_weights_give_odds_and_name_their_source() -> TestResult {
    let database = belts_with_weights("")?;
    let base = database.details(DatabaseCategory::Bases, "Heavy Belt")?;
    let [pool] = link_names(&base, "Odds of its modifiers")
        .try_into()
        .map_err(|_| "no link to the odds")?;
    let belt = database.details(DatabaseCategory::Modifiers, &pool)?;
    let normal = "Normal modifiers";
    let Some(SectionBody::Affixes {
        lists,
        note: Some(note),
        ..
    }) = section(&belt, normal)
    else {
        return Err("no note".into());
    };
    assert_eq!(
        note,
        "Weights are estimates from Craft of Exile for patch 1.0."
    );
    let life = affix(&belt, normal, "to maximum Life").ok_or("no life")?;
    let mut choices = OddsChoices::default();
    choices.toggle_wanted(&belt.sections, life, 0);
    let odds = choices.odds(&belt.sections);
    let count = u32::try_from(tiers(lists).count())?;
    assert_eq!((odds.wanted, odds.total), (500, 500 * count));
    Ok(())
}

#[test]
fn a_pool_with_an_unknown_weight_has_no_odds() -> TestResult {
    let database = belts_with_weights("IncreasedLife")?;
    let belt = database.details(DatabaseCategory::Bases, "Heavy Belt")?;
    let Some(SectionBody::Affixes {
        lists,
        has_weights: true,
        pool: None,
        note: Some(note),
        ..
    }) = section(&belt, "Normal modifiers")
    else {
        return Err("the belt has odds".into());
    };
    assert_eq!(
        note,
        "Weights are estimates from Craft of Exile for patch 1.0. There are no odds, because the \
         weight of 1 modifier is not known."
    );
    let groups = lists.iter().flat_map(|list| &list.groups);
    let unknown: Vec<&str> = groups
        .filter(|group| !has_known_weights(group))
        .map(|group| group.group.as_str())
        .collect();
    assert_eq!(unknown, ["IncreasedLife"]);
    Ok(())
}

#[test]
fn a_perfect_orb_excludes_the_low_tiers() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let currency = database.session.tiered_currency(Game::Poe2)?;
    let perfect = currency.iter().find(|it| it.name == "Perfect Exalted Orb");
    let level = perfect.ok_or("no orb")?.min_modifier_level;
    assert_eq!(level, 50);
    let bow = database.details(DatabaseCategory::Modifiers, "Bow")?;
    let Some(SectionBody::Affixes { lists, .. }) = section(&bow, "Normal modifiers") else {
        return Err("no modifiers".into());
    };
    let levels = |choices: &OddsChoices, text: &str| -> Vec<u16> {
        let mut groups = lists.iter().flat_map(|list| &list.groups);
        let group = groups.find(|group| group.display_label.contains(text));
        let tiers = group.into_iter().flat_map(|group| {
            let tiers = group.tiers.iter();
            tiers.filter(|tier| choices.allows(group, tier))
        });
        tiers.map(|tier| tier.level).collect()
    };
    let mut choices = OddsChoices::default();
    let total = choices.odds(&bow.sections).total;
    choices.min_modifier_level = level;
    assert!(choices.odds(&bow.sections).total < total);
    assert_eq!(levels(&choices, "to Dexterity"), [74, 66, 55]);
    // All tiers have a lower level, so only the best one rolls.
    assert_eq!(levels(&choices, "increased Light Radius"), [30]);
    // The best tier is the one that the item level allows.
    choices.item_level = 54;
    assert_eq!(levels(&choices, "to Dexterity"), [44]);
    choices.item_level = 49;
    assert!(!choices.can_use_currency());
    assert_eq!(choices.odds(&bow.sections).total, 0);
    Ok(())
}

#[test]
fn poe1_has_no_currency_with_a_minimum_modifier_level() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    assert_eq!(database.session.tiered_currency(Game::Poe1)?, []);
    Ok(())
}
