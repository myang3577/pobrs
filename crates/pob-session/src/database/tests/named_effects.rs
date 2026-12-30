//! Named effects in the committed item and tree data.

use super::*;
use pob_build::VariantSlot;

fn select(
    database: &Database,
    item: &str,
    variant: u32,
) -> Result<EntryDetails, Box<dyn std::error::Error>> {
    let category = DatabaseCategory::Uniques;
    let EntryCard::Item(card) = database.details(category, item)?.card else {
        return Err("no item card".into());
    };
    let choice = VariantChoice::Selected {
        raw: card.raw,
        slot: VariantSlot::Primary,
        variant,
    };
    database.details_at(category, item, &choice)
}

fn check_passives(database: &Database, details: &EntryDetails, expected: &[&str]) -> TestResult {
    let Some(SectionBody::Effects { groups, .. }) = section(details, "Passive skills") else {
        return Err(format!("no passives for {expected:?}").into());
    };
    let rows = groups.iter().flat_map(|group| &group.rows);
    let names: Vec<_> = rows.clone().map(|row| row.entry.name.as_str()).collect();
    assert_eq!(names, expected);
    let data = database.game_data()?;
    for row in rows {
        assert!(database.has(&row.entry.id));
        let node = data
            .tree
            .node(row.entry.id.key.parse()?)
            .ok_or("missing node")?;
        assert_eq!(row.effects[0].lines, node.stats);
    }
    Ok(())
}

#[test]
fn named_passives_follow_the_variant_in_both_games() -> TestResult {
    for (game, item, name) in [
        (Game::Poe1, "Megalomaniac", "Advance Guard"),
        (Game::Poe2, "Megalomaniac", "A Debt to Darkness"),
    ] {
        let database = Database::open(game)?;
        let choice = VariantChoice::Found(name.to_owned());
        let details = database.details_at(DatabaseCategory::Uniques, item, &choice)?;
        let Some(SectionBody::Effects { groups, .. }) = section(&details, "Passive skills") else {
            return Err("no passives".into());
        };
        assert!(groups[0].rows.iter().any(|row| row.entry.name == name));
        assert!(links(&details).all(|link| database.has(&link.id)));
    }
    Ok(())
}

#[test]
fn the_passives_of_items_link_to_their_stats() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    for (item, name) in [
        ("Hyrri's Ire", "Acrobatics"),
        ("One With Nothing", "Hollow Palm Technique"),
        ("Forbidden Flame", "Bane of Legends"),
        ("Forbidden Flesh", "Bane of Legends"),
    ] {
        let choice = VariantChoice::Found(name.to_owned());
        let details = database.details_at(DatabaseCategory::Uniques, item, &choice)?;
        check_passives(&database, &details, &[name])?;
    }
    let ring = select(&database, "Precursor's Emblem", 30)?;
    check_passives(&database, &ring, &["Iron Reflexes"])?;
    let jewel = select(&database, "Impossible Escape", 1)?;
    check_passives(&database, &jewel, &["Acrobatics"])?;
    let base = database.details(DatabaseCategory::Bases, "Oscillating Sceptre")?;
    check_passives(&database, &base, &["Elemental Overload"])?;
    Ok(())
}

#[test]
fn a_rune_names_a_keystone_but_a_skill_name_does_not() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let rune = database.details(DatabaseCategory::Runes, "Legacy of Ezomyte Peak")?;
    check_passives(&database, &rune, &["Unwavering Stance"])?;
    let base = database.details(DatabaseCategory::Bases, "Conduit Trap")?;
    assert!(section(&base, "Passive skills").is_none());
    let jewel = select(&database, "From Nothing", 5)?;
    check_passives(&database, &jewel, &["Blood Magic"])?;
    Ok(())
}

#[test]
fn shrine_buffs_and_rampage_use_configuration_text() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let passive = database.details(DatabaseCategory::Passives, "Harmony of Purpose")?;
    let Some(SectionBody::Lines(shrines)) = section(&passive, "Shrine buffs in the game") else {
        return Err("no shrines".into());
    };
    assert_eq!(shrines.len(), 25);
    let armour = database.details(DatabaseCategory::Uniques, "Blunderbore")?;
    let Some(SectionBody::Lines(buffs)) = section(&armour, "Shrine buffs") else {
        return Err("no buffs".into());
    };
    assert_eq!(buffs.len(), 2);
    assert!(
        buffs
            .iter()
            .any(|line| line.starts_with("Lesser Brutal Shrine\n20% increased Damage"))
    );
    let gloves = database.details(DatabaseCategory::Uniques, "Shadows and Dust")?;
    let Some(SectionBody::Lines(rampage)) = section(&gloves, "Rampage") else {
        return Err("no Rampage".into());
    };
    assert!(
        rampage
            .iter()
            .any(|line| line == "2% increased Damage per 20 Rampage")
    );
    Ok(())
}

#[test]
fn reminders_follow_their_modifiers_on_tattoos_and_pantheon_cards() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let tattoo = database.details(
        DatabaseCategory::Tattoos,
        "Honoured Tattoo of the Barbarian",
    )?;
    assert!(text_lines(&tattoo).contains(&"(Maximum Resistances cannot be raised above 90%)"));
    let god = database.details(DatabaseCategory::Pantheon, "Soul of the Brine King")?;
    assert!(text_lines(&god).contains(&"(Chill reduces Action Speed by up to 30%)"));
    Ok(())
}

#[test]
fn upgrade_links_work_in_both_directions() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    for (item, title, other) in [
        ("Eye of Chayula", "Upgrades to", "Presence of Chayula"),
        ("Presence of Chayula", "Upgraded from", "Eye of Chayula"),
    ] {
        let details = database.details(DatabaseCategory::Uniques, item)?;
        assert_eq!(link_names(&details, title), [other]);
        assert!(found(&database, DatabaseCategory::Uniques, other).contains(&item));
        assert!(links(&details).all(|link| database.has(&link.id)));
    }
    Ok(())
}
