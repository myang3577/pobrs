//! Tests for the runes whose text names other content: the legacy runes, and the modifiers that a
//! rune unlocks.

use pob_data_gen::game_data::AffixSource;

use super::*;

/// The groups of effects in the section `title` of `details`.
fn groups<'a>(details: &'a EntryDetails, title: &str) -> &'a [EffectGroup] {
    match section(details, title) {
        Some(SectionBody::Effects { groups, .. }) => groups,
        _ => &[],
    }
}

/// The lines of `effect`, with the heading of each block before them.
fn effect_lines(effect: &EntryEffect) -> Vec<&str> {
    let blocks = effect.effects.iter();
    blocks
        .flat_map(|block| block.heading.iter().chain(&block.lines))
        .map(String::as_str)
        .collect()
}

#[test]
fn aldurs_legacy_lists_each_legacy_rune_with_its_effect() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let details = database.details(DatabaseCategory::Runes, "Aldur's Legacy")?;
    let groups = groups(&details, "Runes that it can create");
    let rows: Vec<&EntryEffect> = groups.iter().flat_map(|group| &group.rows).collect();
    assert_eq!(rows.len(), 73);
    assert!(rows.iter().all(|row| !row.effects[0].lines.is_empty()));
    assert!(links(&details).all(|link| database.has(&link.id)));

    let titles: Vec<&str> = groups.iter().map(|group| group.title.as_str()).collect();
    assert_eq!(titles[..3], ["Body Armour", "Helmet", "Gloves"]);
    let bramblejack = &groups[0].rows[0];
    assert_eq!(bramblejack.entry.name, "Legacy of Bramblejack");
    assert_eq!(
        effect_lines(bramblejack),
        [
            "250% of Melee Physical Damage taken reflected to Attacker",
            "Bonded",
            "Regenerate 3% of maximum Life per second while Surrounded"
        ]
    );
    Ok(())
}

/// The list shows the effect of a rune once, for all of its item types.
#[test]
fn a_legacy_rune_has_the_same_effect_in_each_item_type() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let game_data = database.game_data()?;
    let runes = game_data.data.runes.iter();
    for rune in runes.filter(|rune| rune.name.starts_with("Legacy of ")) {
        let mut slots = rune.slots.iter();
        let first = slots.next().ok_or("no item type")?;
        assert!(
            slots.all(|slot| slot.lines == first.lines && slot.bonded == first.bonded),
            "{}",
            rune.name
        );
    }
    Ok(())
}

#[test]
fn a_unique_and_its_legacy_rune_link_to_each_other() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let dionadair = database.details(DatabaseCategory::Uniques, "Dionadair")?;
    let [group] = groups(&dionadair, "Legacy rune") else {
        return Err("not one group".into());
    };
    let [row] = group.rows.as_slice() else {
        return Err("not one rune".into());
    };
    assert_eq!(row.entry.name, "Legacy of Dionadair");
    assert!(effect_lines(row).contains(&"Stun Threshold is Doubled while Blocking"));

    let rune = database.details(DatabaseCategory::Runes, &row.entry.name)?;
    assert_eq!(link_names(&rune, "Created from"), ["Dionadair"]);
    assert_eq!(link_names(&rune, "Created with"), ["Aldur's Legacy"]);
    assert!(links(&rune).all(|link| database.has(&link.id)));

    // The game data does not have this unique.
    let rune = database.details(DatabaseCategory::Runes, "Legacy of Kingsguard")?;
    assert!(section(&rune, "Created from").is_none());
    assert_eq!(link_names(&rune, "Created with"), ["Aldur's Legacy"]);

    let headhunter = database.details(DatabaseCategory::Uniques, "Headhunter")?;
    assert!(section(&headhunter, "Legacy rune").is_none());
    let desert = database.details(DatabaseCategory::Runes, "Desert Rune")?;
    assert_eq!(desert.sections, []);
    Ok(())
}

#[test]
fn a_rune_shows_the_modifiers_that_it_unlocks() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let runes = [
        ("Uhtred's Sidereus", "Chronomancy modifiers", 17),
        ("Kolr's Hunt", "Marksman modifiers", 28),
        ("Vorana's Carnage", "Berserking modifiers", 30),
        ("Thrud's Might", "Destruction modifiers", 7),
        ("Medved's Tending", "Soul modifiers", 21),
        ("Katla's Gloom", "Decay modifiers", 23),
    ];
    let mut shown = 0;
    for (name, title, count) in runes {
        let details = database.details(DatabaseCategory::Runes, name)?;
        let Some(SectionBody::Affixes {
            lists,
            has_weights: false,
            pool: None,
            ..
        }) = section(&details, title)
        else {
            return Err(format!("{name} has no modifiers").into());
        };
        let titles = lists.iter().map(|list| list.title);
        assert!(titles.eq([Some("Prefixes"), Some("Suffixes")]), "{name}");
        assert_eq!(tiers(lists).count(), count, "{name}");
        shown += count;
    }
    let game_data = database.game_data()?;
    let affixes = game_data.data.item_affixes.iter();
    let unlocked = affixes.filter(|affix| affix.source == AffixSource::RuneInfluenced);
    assert_eq!(unlocked.count(), shown);
    Ok(())
}

#[test]
fn a_search_finds_a_rune_by_the_modifiers_that_it_unlocks() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let runes = |search| found(&database, DatabaseCategory::Runes, search);
    assert_eq!(runes("\"Effect of your Mark Skills\""), ["Kolr's Hunt"]);
    // The effects of the legacy runes find only these runes, and not the one that creates them.
    let stun = "\"Stun Threshold is Doubled while Blocking\"";
    assert_eq!(runes(stun), ["Legacy of Dionadair"]);
    Ok(())
}
