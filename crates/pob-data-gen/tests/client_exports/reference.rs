//! Tests of the committed `data/reference-<game>.json` files.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use pob_core::Game;
use pob_data_gen::extract::pins::{game_pin, parse_pins};
use pob_data_gen::reference::{
    REFERENCE_ART_DIR, ReferenceArt, ReferenceCategory, ReferenceData, ReferenceEntry,
};

use super::{PINS_TOML, TestResult};

fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

fn load(game: Game) -> Result<ReferenceData, String> {
    ReferenceData::load_from_dir(game, &data_dir())
}

/// Checks that the entries have their own IDs, that the entries of a kind are next to each other,
/// and that each entry is clean.
fn check_entries(entries: &[ReferenceEntry], category: &str) {
    let ids: HashSet<_> = entries.iter().map(|entry| &entry.id).collect();
    assert_eq!(ids.len(), entries.len(), "{category} has an ID twice");
    let mut kinds: Vec<_> = entries.iter().map(|entry| &entry.kind).collect();
    kinds.dedup();
    let distinct: HashSet<_> = kinds.iter().collect();
    assert_eq!(distinct.len(), kinds.len(), "{category} mixes its kinds");
    for entry in entries {
        check_entry(entry);
    }
}

/// Checks that `entry` has a name, no marks of the game in its text, and full table rows.
fn check_entry(entry: &ReferenceEntry) {
    assert!(!entry.name.trim().is_empty(), "{entry:?}");
    for line in entry.text.iter().flatten() {
        assert!(!line.contains(['[', ']', '<', '>', '{', '}']), "{entry:?}");
    }
    for table in &entry.tables {
        let width = table.columns.len();
        assert!(table.rows.iter().all(|row| row.len() == width), "{entry:?}");
    }
}

#[test]
fn the_committed_reference_data_matches_the_pins_and_has_clean_entries() -> TestResult {
    let pins = parse_pins(PINS_TOML)?;
    for game in [Game::Poe1, Game::Poe2] {
        let data = load(game)?;
        assert_eq!(Some(data.client_build), game_pin(&pins, game)?.client_build);
        for (category, entries) in &data.entries {
            check_entries(entries, &format!("{game} {category:?}"));
        }
    }
    Ok(())
}

#[test]
fn the_scarabs_are_the_last_fragments_and_essences_have_their_modifiers() -> TestResult {
    let data = load(Game::Poe1)?;
    let last = data.entries[&ReferenceCategory::Fragments].last();
    assert_eq!(
        last.map(|entry| entry.kind.as_str()),
        Some("Scarabs (legacy)")
    );
    for game in [Game::Poe1, Game::Poe2] {
        let data = load(game)?;
        let currency = data.entries[&ReferenceCategory::Currency].iter();
        let essences: Vec<_> = currency.filter(|entry| entry.kind == "Essences").collect();
        assert!(!essences.is_empty(), "{game} has essences");
        for essence in essences {
            assert!(!essence.tables.is_empty(), "{essence:?} has no modifiers");
        }
    }
    Ok(())
}

#[test]
fn each_entry_is_the_current_form_of_its_item() -> TestResult {
    for (game, category, name, label) in [
        (
            Game::Poe1,
            ReferenceCategory::Currency,
            "Fine Incubator",
            "Stack size",
        ),
        (
            Game::Poe1,
            ReferenceCategory::Fragments,
            "Eber's Key",
            "Stack size",
        ),
        (
            Game::Poe2,
            ReferenceCategory::Currency,
            "Ancient Infuser",
            "Exchange fee in gold",
        ),
    ] {
        let data = load(game)?;
        let mut entries = data.entries[&category].iter();
        let entry = entries.find(|entry| entry.name == name);
        let entry = entry.ok_or_else(|| format!("{game} has no {name}"))?;
        assert!(
            entry.facts.iter().any(|fact| fact.label == label),
            "{entry:?}"
        );
    }
    Ok(())
}

#[test]
fn a_modifier_of_a_time_lost_jewel_names_the_passive_skills_that_get_it() -> TestResult {
    let data = load(Game::Poe2)?;
    let mut entries = data.entries[&ReferenceCategory::Currency].iter();
    let entry = entries.find(|entry| entry.name == "Ancient Diluted Liquid Ire");
    let rows = &entry.ok_or("no Ancient Diluted Liquid Ire")?.tables[0].rows;
    for modifier in rows.iter().filter_map(|row| row.last()) {
        assert!(
            modifier.contains("Passive Skills in Radius also grant"),
            "{modifier}"
        );
    }
    Ok(())
}

/// Adds the files in `dir` and its folders to `files`.
fn add_files(dir: &Path, files: &mut HashSet<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            add_files(&path, files)?;
        } else {
            files.insert(path);
        }
    }
    Ok(())
}

#[test]
fn each_committed_picture_belongs_to_an_entry() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let assets = data_dir().join("assets").join(game.to_string());
        let data = load(game)?;
        let art = data.entries.values().flatten();
        let named: HashSet<_> = art
            .filter_map(|entry| match entry.art.as_ref()? {
                ReferenceArt::File(path) => Some(assets.join(path)),
                ReferenceArt::Item(_) => None,
            })
            .collect();
        let mut files = HashSet::new();
        let dir = assets.join(REFERENCE_ART_DIR);
        if dir.is_dir() {
            add_files(&dir, &mut files)?;
        }
        assert_eq!(named, files, "{game}");
    }
    Ok(())
}

#[test]
fn each_divination_card_has_its_picture_and_its_reward() -> TestResult {
    let data = load(Game::Poe1)?;
    for card in &data.entries[&ReferenceCategory::DivinationCards] {
        assert!(matches!(card.art, Some(ReferenceArt::File(_))), "{card:?}");
        assert!(!card.text.is_empty(), "{card:?}");
    }
    Ok(())
}

#[test]
fn the_maps_with_a_tier_come_before_the_old_maps_with_a_name() -> TestResult {
    let data = load(Game::Poe1)?;
    let maps = &data.entries[&ReferenceCategory::Maps];
    assert_eq!(maps[0].name, "Map (Tier 1)");
    let last = maps.last().map(|map| map.kind.as_str());
    assert_eq!(last, Some("Named Maps (legacy)"));
    let names: HashSet<_> = maps.iter().map(|map| &map.name).collect();
    assert_eq!(names.len(), maps.len(), "each map shows once");
    Ok(())
}

#[test]
fn a_crafting_option_has_a_row_for_each_rank_with_its_cost() -> TestResult {
    let data = load(Game::Poe1)?;
    let mut bench = data.entries[&ReferenceCategory::CraftingBench].iter();
    let speed = bench.find(|entry| entry.name == "#% increased Movement Speed");
    let speed = speed.ok_or("no movement speed")?;
    assert_eq!(speed.kind, "Prefixes");
    let rows = &speed.tables[0].rows;
    assert!(rows.len() > 1, "{rows:?}");
    let cost = speed.tables[0]
        .columns
        .iter()
        .position(|name| name == "Cost");
    let cost = cost.ok_or("no cost")?;
    assert!(rows.iter().all(|row| row[cost].contains("x ")), "{rows:?}");
    Ok(())
}

#[test]
fn each_category_about_the_world_has_its_entries() -> TestResult {
    for (game, area, quest, monster, shrine) in [
        (
            Game::Poe1,
            "The Mud Flats",
            "Breaking Some Eggs",
            "Craicic Sand Spitter",
            "Gloom Shrine",
        ),
        (
            Game::Poe2,
            "The Grelwood",
            "Ominous Altars",
            "Quill Crab",
            "Tempest Shrine",
        ),
    ] {
        let data = load(game)?;
        let find = |category, name: &str| {
            let mut entries = data.entries[&category].iter();
            entries
                .find(|entry| entry.name == name)
                .ok_or(format!("{game}: no {name}"))
        };
        let has_table = |entry: &ReferenceEntry, title: &str| {
            entry
                .tables
                .iter()
                .any(|table| table.title == title && !table.rows.is_empty())
        };
        let area = find(ReferenceCategory::Areas, area)?;
        assert_eq!(area.kind, "Act 1");
        assert!(has_table(area, "Monsters"), "{area:?}");
        let quest = find(ReferenceCategory::Quests, quest)?;
        assert!(
            has_table(quest, "Steps") && has_table(quest, "Rewards"),
            "{quest:?}"
        );
        assert_eq!(find(ReferenceCategory::Monsters, monster)?.kind, "Beast");
        let shrine = find(ReferenceCategory::Shrines, shrine)?;
        assert!(shrine.text.len() > 1 && shrine.art.is_some(), "{shrine:?}");
    }
    Ok(())
}

#[test]
fn the_monsters_of_an_area_name_it_and_no_test_monster_is_in_the_data() -> TestResult {
    for (game, area) in [
        (Game::Poe1, "Chayula's Domain"),
        (Game::Poe2, "Lost Catacombs"),
    ] {
        let data = load(game)?;
        let areas = &data.entries[&ReferenceCategory::Areas];
        let area = areas
            .iter()
            .find(|entry| entry.name == area)
            .ok_or("no area")?;
        assert!(
            area.tables.iter().any(|table| table.title == "Monsters"),
            "{area:?}"
        );
        let areas: HashSet<_> = areas.iter().map(|area| (&area.name, &area.kind)).collect();
        for monster in &data.entries[&ReferenceCategory::Monsters] {
            assert!(!monster.id.contains("/Dummy/"), "{monster:?}");
            let places = monster
                .tables
                .iter()
                .filter(|table| table.title != "Versions");
            for row in places.flat_map(|table| &table.rows) {
                let is_known = row[0] == "All maps" || areas.contains(&(&row[0], &row[1]));
                assert!(is_known, "{}: {row:?}", monster.name);
            }
        }
    }
    Ok(())
}

#[test]
fn a_reward_of_a_quest_has_one_rarity() -> TestResult {
    let data = load(Game::Poe1)?;
    let quests = &data.entries[&ReferenceCategory::Quests];
    let feast = quests.iter().find(|quest| quest.name == "The King's Feast");
    let feast = feast.ok_or("no quest")?;
    let rewards = feast.tables.iter().filter(|table| table.title == "Rewards");
    let rewards: Vec<_> = rewards.flat_map(|table| &table.rows).collect();
    assert!(
        rewards.iter().any(|row| row[0].starts_with("Rare ")),
        "{rewards:?}"
    );
    assert!(
        rewards.iter().all(|row| !row[0].starts_with("Magic ")),
        "{rewards:?}"
    );
    Ok(())
}

#[test]
fn each_category_about_a_league_or_a_collection_has_its_entries() -> TestResult {
    for (game, category, kind, name) in [
        (
            Game::Poe1,
            ReferenceCategory::Expedition,
            "Merchants",
            "Tujen, the Haggler",
        ),
        (
            Game::Poe1,
            ReferenceCategory::Expedition,
            "Remnant Rewards",
            "#% increased Pack size",
        ),
        (
            Game::Poe2,
            ReferenceCategory::Expedition,
            "Rune Recipes",
            "Unique Bow",
        ),
        (Game::Poe1, ReferenceCategory::Heist, "Jobs", "Lockpicking"),
        (
            Game::Poe1,
            ReferenceCategory::Sanctum,
            "Pacts",
            "Pyrrhic Pact",
        ),
        (
            Game::Poe1,
            ReferenceCategory::TempleRooms,
            "Tier 3 Rooms",
            "Toxic Grove",
        ),
        (
            Game::Poe1,
            ReferenceCategory::Mercenaries,
            "Duelist",
            "Bastion",
        ),
        (
            Game::Poe1,
            ReferenceCategory::Hideouts,
            "Hideouts",
            "All at Sea Hideout",
        ),
        (
            Game::Poe1,
            ReferenceCategory::Achievements,
            "Achievements",
            "Challenger",
        ),
        (
            Game::Poe2,
            ReferenceCategory::Expedition,
            "Rune Recipes",
            "Exalted Orb",
        ),
        (
            Game::Poe2,
            ReferenceCategory::TrialOfTheSekhemas,
            "Floors",
            "Floor 4",
        ),
        (
            Game::Poe2,
            ReferenceCategory::TempleRooms,
            "Medallions",
            "Juatalotli's Medallion",
        ),
        (
            Game::Poe2,
            ReferenceCategory::Hideouts,
            "Hideouts",
            "Kraken's Cove Hideout",
        ),
        (
            Game::Poe2,
            ReferenceCategory::Achievements,
            "Patch 0.6.0",
            "The Riteseeker",
        ),
    ] {
        let data = load(game)?;
        let mut entries = data.entries[&category].iter();
        let has_entry = entries.any(|entry| entry.kind == kind && entry.name == name);
        assert!(has_entry, "{game}: {kind}, {name}");
    }
    Ok(())
}

#[test]
fn an_effect_that_counts_down_is_one_entry_with_its_highest_number() -> TestResult {
    for (game, category) in [
        (Game::Poe1, ReferenceCategory::Sanctum),
        (Game::Poe2, ReferenceCategory::TrialOfTheSekhemas),
    ] {
        let data = load(game)?;
        let mut effects = data.entries[&category].iter();
        let blade = effects.find(|entry| entry.name == "Assassin's Blade");
        let blade = blade.ok_or("no effect")?;
        assert_eq!(blade.text.len(), 1, "{blade:?}");
        assert!(blade.text[0][0].starts_with("The next 1"), "{blade:?}");
    }
    Ok(())
}

#[test]
fn each_text_about_a_league_is_complete() -> TestResult {
    for (game, category) in [
        (Game::Poe1, ReferenceCategory::Expedition),
        (Game::Poe1, ReferenceCategory::Heist),
        (Game::Poe1, ReferenceCategory::Sanctum),
        (Game::Poe1, ReferenceCategory::TempleRooms),
        (Game::Poe2, ReferenceCategory::Expedition),
        (Game::Poe2, ReferenceCategory::TrialOfTheSekhemas),
        (Game::Poe2, ReferenceCategory::TempleRooms),
    ] {
        for entry in &load(game)?.entries[&category] {
            let lines = entry.text.iter().flatten().chain([&entry.name]);
            for line in lines {
                let is_clean = !line.contains(['[', '{', '}', '<']) && !line.contains("UNUSED");
                assert!(is_clean, "{game} {category:?}: {line}");
            }
            let needs_text = entry.kind == "Rogue Equipment" || entry.kind.ends_with(" Rooms");
            assert!(!needs_text || !entry.text.is_empty(), "{game}: {entry:?}");
        }
    }
    Ok(())
}

#[test]
fn a_temple_room_has_the_values_of_its_tier() -> TestResult {
    let data = load(Game::Poe2)?;
    let rooms = &data.entries[&ReferenceCategory::TempleRooms];
    for (name, value) in [("Guardhouse", "8%"), ("Hall of War", "16%")] {
        let room = rooms
            .iter()
            .find(|room| room.name == name)
            .ok_or("no room")?;
        assert!(room.text[0][0].starts_with(value), "{room:?}");
    }
    Ok(())
}

#[test]
fn a_part_of_a_challenge_says_how_often_it_is_needed() -> TestResult {
    let data = load(Game::Poe1)?;
    let mut challenges = data.entries[&ReferenceCategory::Achievements].iter();
    let towers = challenges.find(|entry| entry.name == "Spend Blight Resources");
    let towers = towers.ok_or("no challenge")?;
    assert_eq!(towers.tables[0].columns, ["Part", "Times"]);
    assert_eq!(towers.tables[0].rows[0], ["Cold", "200000"]);
    Ok(())
}
