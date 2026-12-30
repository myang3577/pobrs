//! Tests for the database on the committed game data.

mod cards;
mod enchantments;
mod gem_levels;
mod items;
mod odds;

use std::collections::HashSet;

use pob_build::{AffixTierOption, GameData, base_affixes};
use pob_core::Game;

use super::modifiers::pools;
use super::*;
use crate::settings::bundled_data::development_data_dir;
use crate::tests::test_state;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The entries of the committed data of a game, and its session.
struct Database {
    session: BuildSession,
    game: Game,
    categories: Vec<CategoryEntries>,
}

impl Database {
    fn open(game: Game) -> Result<Self, Box<dyn std::error::Error>> {
        let session = test_state();
        let data = GameData::load_from_dir(game, &development_data_dir())?;
        session.lock()?.load_game_data(data);
        session.lock()?.new_build(game)?;
        let categories = session.database_entries(game)?.ok_or("no game data")?;
        Ok(Self {
            session,
            game,
            categories,
        })
    }

    fn entries(&self, category: DatabaseCategory) -> &[DatabaseEntry] {
        self.categories
            .iter()
            .find(|entries| entries.category == category)
            .map_or(&[], |entries| &entries.entries)
    }

    fn has(&self, id: &EntryId) -> bool {
        self.entries(id.category)
            .iter()
            .any(|entry| entry.key == id.key)
    }

    fn details(
        &self,
        category: DatabaseCategory,
        name: &str,
    ) -> Result<EntryDetails, Box<dyn std::error::Error>> {
        self.details_at(category, name, &newest())
    }

    /// The details of the entry `name` at the variant of `choice`.
    fn details_at(
        &self,
        category: DatabaseCategory,
        name: &str,
        choice: &VariantChoice,
    ) -> Result<EntryDetails, Box<dyn std::error::Error>> {
        let entry = self
            .entries(category)
            .iter()
            .find(|entry| entry.name == name)
            .ok_or_else(|| format!("no entry {name}"))?;
        let id = EntryId {
            category,
            key: entry.key.clone(),
        };
        let details = self.session.database_details(self.game, &id, choice)?;
        Ok(details.ok_or("no details")?)
    }

    /// Checks that each category has entries with their own keys, and that the details of a
    /// sample of them open and link to entries that exist.
    fn check_entries(&self) -> TestResult {
        for category in &self.categories {
            let (entries, category) = (&category.entries, category.category);
            assert!(!entries.is_empty(), "{category:?} has entries");
            let keys: HashSet<&str> = entries.iter().map(|entry| entry.key.as_str()).collect();
            assert_eq!(keys.len(), entries.len(), "{category:?} keys");
            for entry in entries.iter().step_by(entries.len() / 8 + 1) {
                assert!(!entry.name.trim().is_empty(), "{entry:?}");
                let id = EntryId {
                    category,
                    key: entry.key.clone(),
                };
                let details = self
                    .session
                    .database_details(self.game, &id, &newest())?
                    .ok_or_else(|| format!("no details of {id:?}"))?;
                for link in links(&details) {
                    assert!(self.has(&link.id), "{id:?} links to {link:?}");
                }
            }
        }
        Ok(())
    }
}

/// The variant that shows without a search.
const fn newest() -> VariantChoice {
    VariantChoice::Found(String::new())
}

fn links(details: &EntryDetails) -> impl Iterator<Item = &EntryLink> {
    let sections = details.sections.iter();
    sections.flat_map(|section| match &section.body {
        SectionBody::Links(links) => links.iter().collect(),
        SectionBody::Effects { groups, .. } => groups
            .iter()
            .flat_map(|group| &group.rows)
            .map(|effect| &effect.entry)
            .collect(),
        SectionBody::Quality {
            additional: Some(additional),
            ..
        } => vec![&additional.passive],
        _ => Vec::new(),
    })
}

/// The section `title` of `details`.
fn section<'a>(details: &'a EntryDetails, title: &str) -> Option<&'a SectionBody> {
    let mut sections = details.sections.iter();
    sections
        .find(|section| section.title == title)
        .map(|section| &section.body)
}

fn link_names(details: &EntryDetails, title: &str) -> Vec<String> {
    match section(details, title) {
        Some(SectionBody::Links(links)) => links.iter().map(|link| link.name.clone()).collect(),
        _ => Vec::new(),
    }
}

/// The tiers of all affixes of `lists`.
fn tiers(lists: &[AffixList]) -> impl Iterator<Item = &AffixTierOption> {
    let groups = lists.iter().flat_map(|list| &list.groups);
    groups.flat_map(|group| &group.tiers)
}

/// The titles of the sections with affixes whose tiers have weights.
fn weighted(details: &EntryDetails) -> Vec<&str> {
    let sections = details.sections.iter();
    sections
        .filter(|section| {
            matches!(
                section.body,
                SectionBody::Affixes {
                    has_weights: true,
                    ..
                }
            )
        })
        .map(|section| section.title.as_str())
        .collect()
}

#[test]
fn without_game_data_there_is_no_database() -> TestResult {
    let session = test_state();
    assert_eq!(session.database_entries(Game::Poe2)?, None);
    Ok(())
}

#[test]
fn the_poe1_database_opens_each_kind_of_entry() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    database.check_entries()?;

    let fireball = database.details(DatabaseCategory::Gems, "Fireball")?;
    let Some(SectionBody::GemLevels(tables)) = section(&fireball, "Levels") else {
        return Err("Fireball has no levels".into());
    };
    let [levels] = tables.as_slice() else {
        return Err("Fireball should have one level table".into());
    };
    assert_eq!(levels.columns.first().map(String::as_str), Some("Level"));
    assert!(
        levels
            .columns
            .iter()
            .any(|column| column == "Deals # Fire Damage")
    );
    assert!(
        !levels
            .columns
            .iter()
            .any(|column| column == "Critical strike chance"),
        "constant critical strike chance stays in the card"
    );
    assert!(
        levels
            .rows
            .iter()
            .all(|row| row.len() == levels.columns.len())
    );
    let supports = link_names(&fireball, "Support gems");
    assert!(supports.contains(&"Added Fire Damage".to_owned()));
    assert!(!supports.contains(&"Melee Splash".to_owned()));

    let headhunter = database.details(DatabaseCategory::Uniques, "Headhunter")?;
    assert_eq!(link_names(&headhunter, "Base item"), ["Leather Belt"]);
    let belt = database.details(DatabaseCategory::Bases, "Leather Belt")?;
    assert!(link_names(&belt, "Uniques with this base").contains(&"Headhunter".to_owned()));
    let weighted = weighted(&belt);
    assert!(weighted.contains(&"Normal modifiers") && weighted.contains(&"Hunter"));
    assert!(
        !weighted.contains(&"Essences"),
        "an essence always gives its modifier"
    );
    Ok(())
}

/// The lines of the text card of `details`.
fn text_lines(details: &EntryDetails) -> Vec<&str> {
    match &details.card {
        EntryCard::Text(blocks) => blocks
            .iter()
            .flat_map(|block| &block.lines)
            .map(String::as_str)
            .collect(),
        _ => Vec::new(),
    }
}

#[test]
fn an_influence_adds_its_elevated_modifiers() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let plate = database.details(DatabaseCategory::Bases, "Astral Plate")?;
    let Some(SectionBody::Affixes { lists, .. }) = section(&plate, "Crusader") else {
        return Err("Astral Plate has no Crusader modifiers".into());
    };
    let mut tiers = tiers(lists);
    assert!(tiers.any(|tier| tier.affix_name.contains("Elevated") && tier.weight == 0));
    for base in ["Cobalt Jewel", "Large Cluster Jewel", "Granite Flask"] {
        let details = database.details(DatabaseCategory::Bases, base)?;
        assert!(section(&details, "Normal modifiers").is_some(), "{base}");
        assert!(section(&details, "Crusader").is_none(), "{base}");
    }
    Ok(())
}

#[test]
fn a_cluster_jewel_shows_the_range_of_a_weight_that_depends_on_its_skill() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let jewel = database.details(DatabaseCategory::Bases, "Large Cluster Jewel")?;
    let Some(SectionBody::Affixes {
        lists,
        weight_ranges: ranges,
        ..
    }) = section(&jewel, "Normal modifiers")
    else {
        return Err("no modifiers".into());
    };
    assert!(ranges.values().all(|(low, high)| low < high));
    // The jewels with a skill for one kind of damage exclude it.
    let speed = "Added Small Passive Skills also grant: 3% increased Attack Speed";
    let mut tiers = tiers(lists);
    let tier = tiers.find(|tier| tier.lines == [speed]);
    let tier = tier.ok_or("no attack speed")?;
    assert_eq!((ranges.get(&tier.id), tier.weight), (Some(&(0, 250)), 250));
    Ok(())
}

#[test]
fn a_companion_reserves_a_percentage_of_spirit() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let beast = database
        .entries(DatabaseCategory::Monsters)
        .iter()
        .find(|entry| entry.kind() == Some("Beast"))
        .ok_or("no beast")?;
    let details = database.details(DatabaseCategory::Monsters, &beast.name)?;
    let has = |start: &str, is_percent: bool| {
        text_lines(&details)
            .iter()
            .any(|line| line.starts_with(start) && line.ends_with('%') == is_percent)
    };
    assert!(has("Spirit as a Companion: ", true));
    assert!(has("Spirit as a Spectre: ", false));
    Ok(())
}

#[test]
fn a_card_does_not_depend_on_the_open_build() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let card = |database: &Database| database.details(DatabaseCategory::Uniques, "Headhunter");
    let before = card(&database)?;
    let EntryCard::Item(item) = &before.card else {
        return Err("Headhunter has no item card".into());
    };
    assert!(item.card.as_ref().is_some_and(|card| card.build.is_none()));
    database.session.new_build(Game::Poe2)?;
    assert_eq!(card(&database)?, before);
    Ok(())
}

#[test]
fn the_poe2_database_shows_no_weights() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    database.check_entries()?;

    let belt = database.details(DatabaseCategory::Bases, "Heavy Belt")?;
    assert!(matches!(
        section(&belt, "Normal modifiers"),
        Some(SectionBody::Affixes { lists, .. })
            if lists.iter().map(|list| list.title).eq([Some("Prefixes"), Some("Suffixes")])
    ));
    assert_eq!(weighted(&belt), [] as [&str; 0]);
    Ok(())
}

/// Checks that each base is in one pool, and that its modifiers are those of its pool.
fn check_pools(game: Game) -> TestResult {
    let database = Database::open(game)?;
    let game_data = database.session.lock()?.game_data_shared(game);
    let game_data = game_data.ok_or("no game data")?;
    let bases = database.session.list_base_items(game)?;
    let pools = pools(&database.session, &game_data)?;
    let pooled: usize = pools.iter().map(|pool| pool.bases.len()).sum();
    assert_eq!(pooled, bases.len());
    let names: HashSet<&str> = pools.iter().map(|pool| pool.name.as_str()).collect();
    assert_eq!(names.len(), pools.len(), "each pool has its own name");
    for pool in &pools {
        let affixes = pool.affixes(&game_data, None);
        // One base of each pool, because all of them take minutes.
        let base = pool.bases.last().ok_or("no bases")?;
        let mut defs = game_data.data.bases.iter();
        let def = defs.find(|def| def.base_id == base.base_id && def.name == base.name);
        let own = base_affixes(&game_data, def.ok_or("no base")?, None);
        assert!(own == affixes, "{} is in {}", base.name, pool.name);
    }
    Ok(())
}

#[test]
fn the_poe1_bases_of_a_pool_have_the_same_modifiers() -> TestResult {
    check_pools(Game::Poe1)
}

#[test]
fn the_poe2_bases_of_a_pool_have_the_same_modifiers() -> TestResult {
    check_pools(Game::Poe2)
}

#[test]
fn a_type_of_item_shows_its_modifiers_and_its_bases() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let boots = database.details(DatabaseCategory::Modifiers, "Boots (Armour)")?;
    let Some(SectionBody::Affixes { lists, .. }) = section(&boots, "Normal modifiers") else {
        return Err("no modifiers".into());
    };
    let titles: Vec<_> = lists.iter().map(|list| list.title).collect();
    assert_eq!(titles, [Some("Prefixes"), Some("Suffixes")]);
    let has_speed = |list: &AffixList| {
        let mut groups = list.groups.iter();
        groups.any(|group| group.display_label.contains("increased Movement Speed"))
    };
    assert_eq!(
        lists.iter().map(has_speed).collect::<Vec<_>>(),
        [true, false]
    );
    let bases = link_names(&boots, "Base items with these modifiers");
    assert!(bases.contains(&"Titan Greaves".to_owned()));
    assert!(!bases.contains(&"Sorcerer Boots".to_owned()));
    Ok(())
}

#[test]
fn a_search_puts_the_matching_names_first() {
    let entry = |name: &str, kind: &str, line: &str| DatabaseEntry {
        key: name.to_owned(),
        name: name.to_owned(),
        detail: String::new(),
        filters: vec![EntryFilter::Kind(kind.to_owned())],
        lines: vec![line.to_owned()],
        art: EntryArt::None,
    };
    let sparks = [
        entry("Charged Sparks", "Support", ""),
        entry("Spark", "Spell", ""),
    ];
    let shown = matching(&sparks, "spark", None);
    assert_eq!(shown.rows, [1, 0]);
    assert_eq!(shown.best, Some(MatchRank::Exact));
    let entries = [
        entry("Arc", "Spell", "Chains to ignited enemies"),
        entry("Ignite Mastery", "Mastery", "More damage"),
        entry("Fireball", "Spell", "Explodes"),
    ];
    let shown = |search: &str| matching(&entries, search, None).rows;
    assert_eq!(shown("ignite"), [1, 0]);
    assert_eq!(shown("-ignited"), [1, 2]);
    assert_eq!(shown(" "), [0, 1, 2]);
    assert_eq!(matching(&entries, "arc -ignited", None), Matches::default());
    let spell = EntryFilter::Kind("Spell".to_owned());
    let shown = matching(&entries, "ignite", Some(&spell));
    assert_eq!(shown.rows, [0]);
    assert_eq!(shown.best, Some(MatchRank::Text));
    let mastery = EntryFilter::Kind("Mastery".to_owned());
    assert_eq!(
        filters(&entries).into_iter().collect::<Vec<_>>(),
        [(mastery, vec![1]), (spell, vec![0, 2])]
    );
}

#[test]
fn gems_and_ascendancy_passives_have_their_filters() -> TestResult {
    let database = Database::open(Game::Poe1)?;
    let names = |category, filter: &EntryFilter| -> Vec<&str> {
        let entries = database.entries(category);
        let rows = matching(entries, "", Some(filter)).rows;
        rows.into_iter()
            .map(|row| entries[row].name.as_str())
            .collect()
    };
    let blue = names(
        DatabaseCategory::Gems,
        &EntryFilter::Attribute(Attribute::Intelligence),
    );
    assert!(blue.contains(&"Fireball") && !blue.contains(&"Cleave"));
    let fire = names(DatabaseCategory::Gems, &EntryFilter::Tag("Fire".to_owned()));
    assert!(fire.contains(&"Fireball") && !fire.contains(&"Frostbolt"));
    let templar = names(
        DatabaseCategory::Passives,
        &EntryFilter::Class("Templar".to_owned()),
    );
    assert!(templar.contains(&"Augury of Penitence") && !templar.contains(&"Resolute Technique"));
    Ok(())
}

/// The effects of quality on the gem `name`, and its additional effects with their passive.
fn quality(
    database: &Database,
    name: &str,
) -> Result<(Vec<TextBlock>, Option<AdditionalQuality>), Box<dyn std::error::Error>> {
    let details = database.details(DatabaseCategory::Gems, name)?;
    match section(&details, "Quality") {
        Some(SectionBody::Quality { normal, additional }) => {
            Ok((normal.clone(), additional.clone()))
        }
        _ => Err(format!("{name} has no quality").into()),
    }
}

#[test]
fn the_passive_for_additional_quality_effects_lists_each_gem_once() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let details = database.details(DatabaseCategory::Passives, "Advanced Thaumaturgy")?;
    let [
        DetailSection {
            body: SectionBody::Effects { groups, .. },
            ..
        },
    ] = details.sections.as_slice()
    else {
        return Err("no list of effects".into());
    };
    let labels: Vec<&str> = groups.iter().map(|group| group.title.as_str()).collect();
    let expected = [
        "Strength",
        "Dexterity",
        "Intelligence",
        "Strength and Dexterity",
        "Strength and Intelligence",
        "Dexterity and Intelligence",
        "No attribute",
    ];
    assert_eq!(labels, expected);
    let mut shown: Vec<&str> = links(&details).map(|link| link.id.key.as_str()).collect();
    shown.sort_unstable();
    assert!(links(&details).all(|link| database.has(&link.id)));

    let game_data = database.session.lock()?.game_data_shared(Game::Poe2);
    let data = &game_data.as_ref().ok_or("no game data")?.data;
    let has_effect = |key: &str| {
        data.gem_by_id(key).is_some_and(|gem| {
            let granted = std::iter::once(&gem.granted_effect_id);
            let mut skills = granted.chain(&gem.additional_granted_effect_ids);
            skills.any(|id| {
                let skill = data.skill_by_id(id);
                skill.is_some_and(|skill| !skill.alt_quality_stats.is_empty())
            })
        })
    };
    let gems = database.entries(DatabaseCategory::Gems).iter();
    let mut keys: Vec<&str> = gems
        .map(|gem| gem.key.as_str())
        .filter(|key| has_effect(key))
        .collect();
    keys.sort_unstable();
    assert_eq!(shown, keys);

    let blue = groups
        .iter()
        .find(|group| group.title == "Intelligence")
        .ok_or("no blue gems")?;
    let spark = blue.rows.iter().find(|effect| effect.entry.name == "Spark");
    let spark = spark.ok_or("no Spark")?;
    assert_eq!(spark.effects[0].lines, ["Fires +3 Projectiles"]);
    Ok(())
}

#[test]
fn other_passives_do_not_list_the_quality_effects() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let details = database.details(DatabaseCategory::Passives, "Resolute Technique")?;
    assert_eq!(details.sections, []);
    Ok(())
}

#[test]
fn a_poe2_gem_shows_its_quality_effects_and_the_passive_for_the_additional_one() -> TestResult {
    let database = Database::open(Game::Poe2)?;
    let effect = |skill: Option<&str>, lines: &[&str]| TextBlock {
        heading: skill.map(str::to_owned),
        lines: lines.iter().map(|&line| line.to_owned()).collect(),
    };
    let (normal, additional) = quality(&database, "Arc")?;
    assert_eq!(normal, [effect(None, &["Chains +2 times"])]);
    let additional = additional.ok_or("Arc has no additional effect")?;
    let chain = "Projectiles deal 2% more Damage with Hits for each remaining Chain";
    assert_eq!(additional.effects, [effect(None, &[chain])]);
    assert_eq!(additional.passive.name, "Advanced Thaumaturgy");
    assert!(database.has(&additional.passive.id));

    let additional = |name: &str| -> Result<Vec<TextBlock>, Box<dyn std::error::Error>> {
        let (_, additional) = quality(&database, name)?;
        Ok(additional.ok_or("no additional effect")?.effects)
    };
    // The effect belongs to another skill of the gem.
    let darkness = "+2 seconds to Engulfed in Darkness duration";
    assert_eq!(
        additional("Blade of Night")?,
        [effect(Some("Grasp of Darkness"), &[darkness])]
    );
    // One description has both stats.
    let eclipse = [
        "+2 seconds to Darkness loss grace period",
        "+2 Darkness lost per second",
    ];
    assert_eq!(additional("Eclipse")?, [effect(None, &eclipse)]);
    // The scopes of the skill do not describe the stat.
    let fire = "Gains 20% of Physical damage as Fire damage";
    assert_eq!(additional("Seismic Cry")?, [effect(None, &[fire])]);
    Ok(())
}
