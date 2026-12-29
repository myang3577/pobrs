//! Tests for the captured beasts of `PoE` 1.

use std::fs;

use pob_core::Game;
use pob_fixtures::DesktopFixture;
use serde_json::Value;

use super::known::sessions;
use super::{TestResult, check, fixtures};

#[test]
fn a_beast_is_searched_only_by_its_species() -> TestResult {
    for (name, species) in [
        ("beast", "Vivid Vulture"),
        ("beast_unique", "Black M\u{f3}rrigan"),
    ] {
        let check = check(Game::Poe1, name)?;
        assert_eq!(check.name, species);
        let query = check.query();
        assert_eq!(query["type"], species);
        assert_eq!(query["name"], Value::Null);
        assert_eq!(query["filters"], Value::Null);
        assert!(check.filters.is_empty() && check.unknown.is_empty());
    }
    Ok(())
}

#[test]
fn a_beast_has_the_art_of_its_orb() -> TestResult {
    let folder = DesktopFixture::new("beast_art")?;
    let sessions = sessions(&folder);
    let text = fs::read_to_string(fixtures().join("poe1/beast.txt"))?;
    let beast = sessions.read_game_item(Game::Poe1, &text);
    let art = sessions.game_item_art(Game::Poe1, &beast.ok_or("not an item")?);
    assert_eq!(art.as_deref(), Some("items/Currency/BestiaryOrbFull.webp"));
    Ok(())
}
