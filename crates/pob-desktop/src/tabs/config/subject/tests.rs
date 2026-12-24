//! The subjects, the icons, and the names of the options of both games.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;
use pob_data_gen::default_tree_version;
use pob_session::settings::bundled_data::development_data_dir;
use pob_session::views::config_tab::label::short_label;
use rubigo::IconName;
use serde::Deserialize;

use super::super::render::art::CATEGORIES;
use super::pattern::matches;
use super::rules::{counts, section_subject};
use super::{Subject, art_names, art_of, icon_of, sprite_key, subject_of, tile_of_count};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The part of the exported game data with the options.
#[derive(Deserialize)]
struct Exported {
    config_options: Vec<Section>,
}

#[derive(Deserialize)]
struct Section {
    name: String,
    options: Vec<Named>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
    label: String,
}

fn sections(game: &str) -> Result<Vec<Section>, Box<dyn std::error::Error>> {
    let path = development_data_dir().join(format!("game-data-{game}.json"));
    let exported: Exported = serde_json::from_slice(&std::fs::read(path)?)?;
    Ok(exported.config_options)
}

/// The options with the names of their sections.
fn options(sections: &[Section]) -> impl Iterator<Item = (&str, &Named)> {
    sections.iter().flat_map(|section| {
        let options = section.options.iter();
        options.map(|option| (section.name.as_str(), option))
    })
}

#[test]
fn every_option_of_both_games_has_a_subject_and_an_icon() -> TestResult {
    let mut used = BTreeSet::from([Subject::CustomModifiers]);
    let mut pairs = BTreeSet::new();
    for game in ["poe1", "poe2"] {
        let sections = sections(game)?;
        assert!(!sections.is_empty(), "{game} has options");
        for (section, option) in options(&sections) {
            assert!(
                section_subject(section).is_some(),
                "{game}: the section {section} has a subject"
            );
            used.insert(subject_of(section, &option.name));
            assert!(IconName::ALL.contains(&icon_of(section, &option.name)));
            if tile_of_count(&option.name).is_some() {
                pairs.insert(option.name.clone());
            }
        }
    }
    let subjects = BTreeSet::from(Subject::ALL);
    assert_eq!(used, subjects, "each subject has options");
    let counts: BTreeSet<String> = counts()
        .iter()
        .map(|(_, count)| (*count).to_owned())
        .collect();
    assert_eq!(pairs, counts, "each count of a tile is an option");
    Ok(())
}

#[test]
fn a_short_name_is_no_question_and_names_one_option_of_its_subject() -> TestResult {
    for game in ["poe1", "poe2"] {
        let sections = sections(game)?;
        let mut names = BTreeSet::new();
        for (section, option) in options(&sections) {
            let name = short_label(&option.label);
            assert!(!name.ends_with(['?', ':']), "{name}");
            let questions = ["Do ", "Are ", "Is ", "Has ", "Have "];
            assert!(
                !questions.iter().any(|word| name.starts_with(word)),
                "{name}"
            );
            let subject = subject_of(section, &option.name);
            // Skill options and map modifiers repeat a label below their headings.
            let repeats = matches!(subject, Subject::Skill | Subject::Map);
            if !repeats && tile_of_count(&option.name).is_none() {
                assert!(
                    names.insert((subject, name.clone())),
                    "{game}: {name} names two options of {subject:?}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn a_count_has_the_subject_of_its_tile() -> TestResult {
    for game in ["poe1", "poe2"] {
        let sections = sections(game)?;
        let subjects: BTreeMap<&str, Subject> = options(&sections)
            .map(|(section, option)| (option.name.as_str(), subject_of(section, &option.name)))
            .collect();
        for (tile, count) in counts() {
            if let (Some(tile_subject), Some(count_subject)) =
                (subjects.get(tile), subjects.get(count))
            {
                assert_eq!(tile_subject, count_subject, "{game}: {tile} and {count}");
            }
        }
    }
    Ok(())
}

#[test]
fn options_go_to_the_subject_that_a_player_looks_for() {
    let combat = "When In Combat";
    let effective = "For Effective DPS";
    for (section, name, subject) in [
        (combat, "usePowerCharges", Subject::Charges),
        (combat, "minionsUsePowerCharges", Subject::Minions),
        (combat, "buffOnslaught", Subject::Buffs),
        (combat, "conditionHitRecently", Subject::Recently),
        (
            combat,
            "conditionUsedMinionSkillRecently",
            Subject::Recently,
        ),
        (combat, "conditionMinionsKilledRecently", Subject::Minions),
        (combat, "conditionOnBurningGround", Subject::State),
        (effective, "conditionEnemyShocked", Subject::Enemy),
        (
            effective,
            "conditionEnemyExitedPresenceRecently",
            Subject::Enemy,
        ),
        (effective, "enemyDistance", Subject::Calculation),
        ("Enemy Stats", "conditionEnemyRareOrUnique", Subject::Enemy),
        ("Enemy Stats", "enemyIsBoss", Subject::Calculation),
        ("General", "bandit", Subject::Character),
        ("General", "ailmentMode", Subject::Calculation),
        (
            "Skill Options",
            "conditionSummonedZombieInPast8Sec",
            Subject::Skill,
        ),
        ("Unknown", "somethingNew", Subject::Calculation),
    ] {
        assert_eq!(subject_of(section, name), subject, "{name}");
    }
    assert_eq!(icon_of(effective, "conditionEnemyShocked"), IconName::Zap);
    assert_eq!(icon_of(combat, "somethingNew"), Subject::Buffs.icon());
}

#[test]
fn a_pattern_is_open_only_where_it_has_a_star() {
    assert!(matches("bandit", "bandit"));
    assert!(!matches("bandit", "banditQuest"));
    assert!(matches("MapPrefix*", "MapPrefix1"));
    assert!(matches("*Ground", "conditionOnChilledGround"));
    assert!(!matches("*Ground", "GroundZero"));
    assert!(matches("*Curse*", "conditionEnemyCursed"));
}

#[test]
fn all_art_is_in_the_tree_art_of_its_game() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let path = development_data_dir().join(format!("assets/{game}/manifest.json"));
        let manifest = GameAssetManifest::from_path(&path)?;
        let tree = manifest.trees.get(default_tree_version(game));
        let sprites = &tree.ok_or("tree art")?.sprites;
        for name in art_names(game) {
            let key = sprite_key(game, name);
            let found = CATEGORIES
                .iter()
                .filter_map(|category| sprites.get(*category))
                .any(|sprites| sprites.contains_key(&key));
            assert!(found, "{game}: {key} is a sprite");
        }
    }
    Ok(())
}

#[test]
fn each_art_shows_an_option_of_its_game() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let sections = sections(&game.to_string())?;
        let used: BTreeSet<&str> = options(&sections)
            .filter_map(|(_, option)| art_of(game, &option.name))
            .collect();
        assert_eq!(used, art_names(game).collect(), "{game}");
    }
    Ok(())
}

#[test]
fn only_things_of_the_game_have_art() {
    for (game, name, art) in [
        (Game::Poe1, "usePowerCharges", Some("chargeint")),
        (
            Game::Poe1,
            "conditionEnemyShocked",
            Some("Elementalist/ShockSpecialisation"),
        ),
        (
            Game::Poe2,
            "conditionEnemyShocked",
            Some("Stormweaver/ShockAddditionalTime"),
        ),
        (Game::Poe1, "minionBuffOnslaught", Some("newnewattackspeed")),
        (Game::Poe2, "buffPhasing", None),
        (Game::Poe1, "conditionOnShockedGround", None),
        (Game::Poe1, "playerCursedWithDespair", None),
        (Game::Poe1, "enemyIsBoss", None),
        (Game::Poe1, "meleeDistance", None),
        (Game::Poe1, "enemyFireResist", None),
        (Game::Poe1, "DisableEHPGainOnBlock", None),
        (Game::Poe1, "warcryMode", None),
    ] {
        assert_eq!(art_of(game, name), art, "{game}: {name}");
    }
}
