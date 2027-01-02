//! Tests for the odds of the modifiers, with the real weights.

use pob_build::AffixGroupOption;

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
    assert!(!has_odds(&belt), "the client has no weights");
    Ok(())
}
