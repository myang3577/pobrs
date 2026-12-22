//! The window label of each kind of build.

use pob_core::Game;
use pob_session::SessionIdError;

use super::{BuildLabel, tool_window_label, window_label};

const NEW_MARAUDER: BuildLabel<'static> = BuildLabel {
    game: Game::Poe1,
    saved_name: None,
    main_skill: None,
    class: "Marauder",
    ascendancy: None,
    level: 1,
};

type TestResult = Result<(), SessionIdError>;

#[test]
fn a_saved_build_shows_its_name() -> TestResult {
    let build = BuildLabel {
        saved_name: Some("Cyclone Slayer"),
        main_skill: Some("Cyclone"),
        ascendancy: Some("Slayer"),
        ..NEW_MARAUDER
    };
    assert_eq!(
        window_label("w1".parse()?, Some(&build), false),
        "Cyclone Slayer · w1"
    );
    Ok(())
}

#[test]
fn a_saved_build_in_a_folder_shows_only_its_name() -> TestResult {
    let build = BuildLabel {
        saved_name: Some("League Start/Cyclone Slayer"),
        ..NEW_MARAUDER
    };
    assert_eq!(
        window_label("w1".parse()?, Some(&build), false),
        "Cyclone Slayer · w1"
    );
    Ok(())
}

#[test]
fn an_unsaved_build_shows_its_main_skill_ascendancy_and_level() -> TestResult {
    let build = BuildLabel {
        main_skill: Some("Dual Strike"),
        class: "Duelist",
        ascendancy: Some("Gladiator"),
        level: 100,
        ..NEW_MARAUDER
    };
    assert_eq!(
        window_label("w3".parse()?, Some(&build), false),
        "Dual Strike Gladiator 100 · w3"
    );
    Ok(())
}

#[test]
fn an_unsaved_build_without_an_ascendancy_shows_its_class() -> TestResult {
    for ascendancy in [None, Some(""), Some("None")] {
        let build = BuildLabel {
            main_skill: Some("Dual Strike of Ambidexterity"),
            class: "Duelist",
            ascendancy,
            level: 12,
            ..NEW_MARAUDER
        };
        assert_eq!(
            window_label("w3".parse()?, Some(&build), false),
            "Dual Strike of Ambidexterity Duelist 12 · w3"
        );
    }
    Ok(())
}

#[test]
fn an_unsaved_build_without_a_skill_is_a_new_build_of_its_class() -> TestResult {
    let build = BuildLabel {
        ascendancy: Some("Juggernaut"),
        level: 40,
        ..NEW_MARAUDER
    };
    assert_eq!(
        window_label("w2".parse()?, Some(&build), false),
        "New Marauder build · w2"
    );
    Ok(())
}

#[test]
fn a_poe2_build_shows_the_game() -> TestResult {
    let build = BuildLabel {
        game: Game::Poe2,
        main_skill: Some("Spark"),
        class: "Sorceress",
        ascendancy: Some("Stormweaver"),
        level: 90,
        ..NEW_MARAUDER
    };
    assert_eq!(
        window_label("w4".parse()?, Some(&build), false),
        "PoE 2 · Spark Stormweaver 90 · w4"
    );
    Ok(())
}

#[test]
fn a_build_with_unsaved_changes_starts_with_a_dot() -> TestResult {
    let saved = BuildLabel {
        saved_name: Some("Cyclone Slayer"),
        ..NEW_MARAUDER
    };
    assert_eq!(
        window_label("w1".parse()?, Some(&saved), true),
        "• Cyclone Slayer · w1"
    );
    let poe2 = BuildLabel {
        game: Game::Poe2,
        class: "Monk",
        ..NEW_MARAUDER
    };
    assert_eq!(
        window_label("w5".parse()?, Some(&poe2), true),
        "• PoE 2 · New Monk build · w5"
    );
    Ok(())
}

#[test]
fn a_window_without_a_build_shows_only_its_session() -> TestResult {
    assert_eq!(window_label("w6".parse()?, None, false), "w6");
    Ok(())
}

#[test]
fn atlas_tool_title_keeps_the_session_suffix() -> TestResult {
    assert_eq!(
        tool_window_label("w1".parse()?, Some("Unnamed atlas tree"), false),
        "Unnamed atlas tree · w1"
    );
    assert_eq!(
        tool_window_label("w2".parse()?, Some("Boss Rush"), true),
        "• Boss Rush · w2"
    );
    Ok(())
}
