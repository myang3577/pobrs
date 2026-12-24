//! The subjects, the icons, and the names of the options of both games.

use std::collections::{BTreeMap, BTreeSet};

use pob_session::settings::bundled_data::development_data_dir;
use pob_session::views::config_tab::label::short_label;
use rubigo::IconName;
use serde::Deserialize;

use super::pattern::matches;
use super::rules::{counts, section_subject};
use super::{Subject, icon_of, subject_of, tile_of_count};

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
