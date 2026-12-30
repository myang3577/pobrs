//! The cards of the unique items and of the base items.

use pob_build::VariantSlot;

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

/// The selectors of `item`: the slot, the shown variant, and the number of variants.
fn selectors(item: &ItemText) -> Vec<(VariantSlot, Option<&str>, usize)> {
    let selectors = item.variants.iter();
    selectors
        .map(|selector| {
            let mut options = selector.options.iter();
            let shown = options.find(|option| Some(option.id) == selector.selected);
            let label = shown.map(|option| option.label.as_str());
            (selector.slot, label, selector.options.len())
        })
        .collect()
}

/// The item card of the unique item `name` at the variant that `search` finds.
fn found(
    database: &Database,
    name: &str,
    search: &str,
) -> Result<ItemText, Box<dyn std::error::Error>> {
    let choice = VariantChoice::Found(search.to_owned());
    match database
        .details_at(DatabaseCategory::Uniques, name, &choice)?
        .card
    {
        EntryCard::Item(item) => Ok(*item),
        _ => Err(format!("{name} has no item card").into()),
    }
}

/// Whether the card of `item` has the modifier `text`.
fn has_line(item: &ItemText, text: &str) -> bool {
    let mut lines = item.card.iter().flat_map(|card| &card.lines);
    lines.any(|line| line.range_text == text)
}

#[test]
fn a_unique_shows_the_chosen_variant_with_its_base() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let uniques = DatabaseCategory::Uniques;
    let acuity = item(&database, uniques, "Atziri's Acuity")?;
    let newest = (VariantSlot::Version, Some("Current"), 4);
    assert_eq!(selectors(&acuity), [newest]);

    let emblem = item(&database, uniques, "Precursor's Emblem")?;
    let sapphire = VariantChoice::Selected {
        raw: emblem.raw,
        slot: VariantSlot::Primary,
        variant: 2,
    };
    let details = database.details_at(uniques, "Precursor's Emblem", &sapphire)?;
    assert_eq!(link_names(&details, "Base item"), ["Sapphire Ring"]);
    let EntryCard::Item(emblem) = details.card else {
        return Err("no item card".into());
    };
    assert_eq!(emblem.base_name, "Sapphire Ring");
    assert!(has_line(&emblem, "+20 to Dexterity") && !has_line(&emblem, "+20 to Intelligence"));
    assert_eq!(
        selectors(&emblem)[0],
        (VariantSlot::Primary, Some("Sapphire Ring"), 64)
    );
    Ok(())
}

#[test]
fn a_search_opens_a_unique_at_the_variant_with_the_text() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let eye = "Watcher's Eye";
    let shown = |search: &str| -> Result<_, Box<dyn std::error::Error>> {
        let item = found(&database, eye, search)?;
        let label = selectors(&item)[0].1.map(str::to_owned);
        Ok((label, item))
    };
    let (first, _) = shown("")?;
    assert_eq!(shown("watcher")?.0, first);
    // The second selector shows this one.
    assert_eq!(shown("blind affected by grace")?.0, first);
    let (label, item) = shown("penetrates lightning wrath")?;
    assert_eq!(label.as_deref(), Some("Wrath: Lightning Penetration"));
    let line = "Damage Penetrates (10-15)% Lightning Resistance while affected by Wrath";
    assert!(has_line(&item, line));

    // The newest version with the line shows, at the variant that has it.
    let eyes = |search: &str| -> Result<Vec<_>, Box<dyn std::error::Error>> {
        let item = found(&database, "Eyes of the Greatwolf", search)?;
        let labels = selectors(&item).into_iter();
        Ok(labels
            .filter_map(|(_, label, _)| label.map(str::to_owned))
            .take(2)
            .collect())
    };
    assert_eq!(eyes("chaos damage")?, ["Pre 3.29.0", "Chaos Damage"]);
    let resistance = eyes("maximum fire resistance")?;
    assert_eq!(resistance, ["Current", "Maximum Fire Resistance"]);
    let robe = found(&database, "Doedre's Skin", "reduced effect of your curses")?;
    assert_eq!(selectors(&robe)[0].1, Some("Pre 3.5.0"));
    Ok(())
}

#[test]
fn a_unique_shows_its_foulborn_modifiers_and_a_search_finds_them() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let uniques = DatabaseCategory::Uniques;
    let details = database.details(uniques, "Mjolner")?;
    let Some(SectionBody::Foulborn(mods)) = section(&details, "Foulborn modifiers") else {
        return Err("no Foulborn modifiers".into());
    };
    let lightning_bolt = "Trigger Level 20 Lightning Bolt on Melee Hit with this Weapon, \
        with a 0.25 second cooldown";
    let bolt = mods.iter().find(|def| def.mutated == [lightning_bolt]);
    assert_eq!(
        bolt.map(|def| def.original.as_slice()),
        Some(
            &[
                "Trigger a Socketed Lightning Spell on Hit, with a 0.25 second Cooldown".to_owned(),
                "Socketed Lightning Spells have no Cost if Triggered".to_owned(),
            ][..]
        )
    );
    let entries = database.entries(uniques);
    let first = |search: &str| {
        let found = matching(entries, search, None).rows;
        found.first().map(|index| entries[*index].name.as_str())
    };
    assert_eq!(
        first("level 20 lightning bolt on melee hit"),
        Some("Mjolner")
    );
    assert_eq!(first("foulborn mjolner"), Some("Mjolner"));

    // Each variant can be Foulborn, so such a search keeps the newest one.
    let newest = item(&database, uniques, "Doedre's Skin")?;
    let foulborn = found(&database, "Doedre's Skin", "foulborn")?;
    assert_eq!(selectors(&foulborn), selectors(&newest));

    let data = database.session.lock()?.game_data_shared(Game::Poe1);
    let data = data.ok_or("no game data")?;
    let names: HashSet<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    let mut foulborn = data.data.foulborn.iter();
    let without_entry = foulborn.find(|def| !names.contains(def.unique.as_str()));
    assert_eq!(without_entry, None);
    Ok(())
}
