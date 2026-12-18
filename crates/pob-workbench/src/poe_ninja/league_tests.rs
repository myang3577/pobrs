//! Tests for the poe.ninja league of a search.

use pob_core::Game;
use pob_fixtures::DesktopFixture;

use super::league_slug;
use crate::{Workbench, WorkbenchError};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn takes_the_league_of_a_poe1_or_poe2_builds_url() {
    assert_eq!(
        league_slug("https://poe.ninja/builds/settlers?class=Juggernaut"),
        "settlers"
    );
    assert_eq!(
        league_slug(" https://poe.ninja/poe2/builds/vaal/character/a/b"),
        "vaal"
    );
    assert_eq!(
        league_slug("HTTP://www.Poe.Ninja/Builds/mercenaries#top"),
        "mercenaries"
    );
}

#[test]
fn keeps_other_text_as_typed() {
    assert_eq!(league_slug("standard"), "standard");
    assert_eq!(
        league_slug("https://poe.ninja/builds"),
        "https://poe.ninja/builds"
    );
    assert_eq!(
        league_slug("https://poe.ninja/builds/"),
        "https://poe.ninja/builds/"
    );
    assert_eq!(
        league_slug("https://example.com/builds/x"),
        "https://example.com/builds/x"
    );
    assert_eq!(league_slug(""), "");
}

#[test]
fn remembers_the_last_league_of_each_game_between_launches() -> TestResult {
    let dir = DesktopFixture::new("poe_ninja_league")?;
    let launch = || Workbench::new(dir.root().join("builds"), dir.root().join("settings.json"));
    let workbench = launch();
    assert_eq!(workbench.poe_ninja_league(Game::Poe1), "");

    workbench.remember_poe_ninja_league(Game::Poe1, " settlers ")?;
    assert_eq!(workbench.poe_ninja_league(Game::Poe1), "settlers");
    assert_eq!(workbench.poe_ninja_league(Game::Poe2), "");

    let next = launch();
    assert_eq!(next.poe_ninja_league(Game::Poe1), "settlers");
    next.remember_poe_ninja_league(Game::Poe2, "vaal")?;
    let contents: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.root().join("settings.json"))?)?;
    assert_eq!(
        contents["poe_ninja_leagues"],
        serde_json::json!({"poe1": "settlers", "poe2": "vaal"})
    );
    Ok(())
}

#[test]
fn a_failed_write_is_an_error() -> TestResult {
    let dir = DesktopFixture::new("poe_ninja_league_write_fails")?;
    let path = dir.root().join("settings.json");
    // A directory in place of the settings file makes any write fail.
    std::fs::create_dir(&path)?;
    let workbench = Workbench::new(dir.root().join("builds"), path);
    let result = workbench.remember_poe_ninja_league(Game::Poe1, "settlers");
    assert!(matches!(result, Err(WorkbenchError::WriteSettings(_))));
    assert_eq!(workbench.poe_ninja_league(Game::Poe1), "");
    Ok(())
}
