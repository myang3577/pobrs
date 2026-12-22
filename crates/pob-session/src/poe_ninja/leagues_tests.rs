//! Tests for the build leagues of the poe.ninja index state. They never call poe.ninja.

use pob_core::Game;

use super::{BuildLeague, BuildLeaguesError, index_state_url, parse_build_leagues};

/// The `PoE` 1 index state, trimmed from the answer of poe.ninja.
const POE1_INDEX_STATE: &str = r#"{
  "economyLeagues": [
    {"name": "Covens", "url": "covens", "displayName": "Covens", "isPrivate": false}
  ],
  "buildLeagues": [
    {"name": "Covens", "url": "covens", "displayName": "Covens", "isPrivate": false},
    {"name": "Hardcore Covens", "url": "covenshc", "displayName": "Hardcore Covens", "isPrivate": false},
    {"name": "Standard", "url": "standard", "displayName": "Standard", "isPrivate": false},
    {"name": "Mamut Rahal (PL90023)", "url": "pl90023", "displayName": "Mamut Rahal", "isPrivate": true}
  ],
  "oldBuildLeagues": [
    {"name": "Allflame", "url": "allflame", "displayName": "Allflame", "isPrivate": false}
  ]
}"#;

/// The `PoE` 2 index state, trimmed from the answer of poe.ninja. Its leagues also have
/// `hardcore` and `indexed`.
const POE2_INDEX_STATE: &str = r#"{
  "economyLeagues": [
    {"name": "Conquerors of Wraeclast", "url": "conquerorsofwraeclast", "displayName": "Conquerors of Wraeclast", "hardcore": false, "indexed": true, "isPrivate": false}
  ],
  "buildLeagues": [
    {"name": "Conquerors of Wraeclast", "url": "conquerorsofwraeclast", "displayName": "Conquerors of Wraeclast", "hardcore": false, "indexed": true, "isPrivate": false},
    {"name": "HC Conquerors of Wraeclast", "url": "conquerorsofwraeclasthc", "displayName": "HC Conquerors of Wraeclast", "hardcore": true, "indexed": false, "isPrivate": false},
    {"name": "Standard", "url": "standard", "displayName": "Standard", "hardcore": false, "indexed": false, "isPrivate": false},
    {"name": "EnMConq (PL89094)", "url": "pl89094", "displayName": "EnMConq", "hardcore": false, "indexed": false, "isPrivate": true}
  ],
  "oldBuildLeagues": [
    {"name": "Forbidden Rites", "url": "forbiddenrites", "displayName": "Forbidden Rites", "hardcore": false, "indexed": false, "isPrivate": false}
  ]
}"#;

type TestResult = Result<(), BuildLeaguesError>;

#[test]
fn poe1_has_the_public_build_leagues_in_order() -> TestResult {
    assert_eq!(
        parse_build_leagues(POE1_INDEX_STATE)?,
        [
            BuildLeague::new("Covens", "covens"),
            BuildLeague::new("Hardcore Covens", "covenshc"),
            BuildLeague::new("Standard", "standard"),
        ]
    );
    Ok(())
}

#[test]
fn poe2_has_the_public_build_leagues_in_order() -> TestResult {
    assert_eq!(
        parse_build_leagues(POE2_INDEX_STATE)?,
        [
            BuildLeague::new("Conquerors of Wraeclast", "conquerorsofwraeclast"),
            BuildLeague::new("HC Conquerors of Wraeclast", "conquerorsofwraeclasthc"),
            BuildLeague::new("Standard", "standard"),
        ]
    );
    Ok(())
}

#[test]
fn a_private_league_between_public_leagues_is_dropped() -> TestResult {
    let json = r#"{"buildLeagues": [
        {"url": "a", "displayName": "A", "isPrivate": false},
        {"url": "pl1", "displayName": "Private", "isPrivate": true},
        {"url": "b", "displayName": "B", "isPrivate": false}
    ]}"#;
    assert_eq!(
        parse_build_leagues(json)?,
        [BuildLeague::new("A", "a"), BuildLeague::new("B", "b")]
    );
    Ok(())
}

#[test]
fn a_list_without_a_public_league_is_an_error() {
    for json in [
        r#"{"buildLeagues": []}"#,
        r#"{"buildLeagues": [{"url": "pl1", "displayName": "P", "isPrivate": true}]}"#,
    ] {
        assert!(matches!(
            parse_build_leagues(json),
            Err(BuildLeaguesError::Empty)
        ));
    }
}

#[test]
fn an_answer_that_is_not_an_index_state_is_an_error() {
    for json in ["", "<html></html>", r#"{"economyLeagues": []}"#] {
        assert!(matches!(
            parse_build_leagues(json),
            Err(BuildLeaguesError::Format(_))
        ));
    }
}

#[test]
fn each_game_has_its_index_state() {
    assert_eq!(
        index_state_url(Game::Poe1),
        "https://poe.ninja/poe1/api/data/index-state"
    );
    assert_eq!(
        index_state_url(Game::Poe2),
        "https://poe.ninja/poe2/api/data/index-state"
    );
}
