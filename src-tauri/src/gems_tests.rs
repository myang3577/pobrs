//! Tests for the gem list command.

use pob_core::Game;
use serde_json::json;

use crate::tests::{test_bundle_internal, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn gem(name: &str, is_support: bool, req_int: u32) -> serde_json::Value {
    json!({
        "id": format!("Gems/{name}"), "name": name, "granted_effect_id": format!("{name}Id"),
        "tags": [], "req_str": 0, "req_dex": 0, "req_int": req_int,
        "natural_max_level": 20, "is_support": is_support,
    })
}

#[test]
fn lists_sorted_gems_of_the_requested_game() -> TestResult {
    let state = test_state();
    assert_eq!(state.list_gems(Game::Poe1)?, []);

    let mut bundle = test_bundle_internal(Game::Poe1)?;
    bundle.data.gems = serde_json::from_value(json!([
        gem("Fireball", false, 100),
        gem("Added Fire Damage", true, 0),
        gem("Arc", false, 100)
    ]))?;
    state.lock()?.load_bundle(bundle);

    let summary: Vec<_> = state
        .list_gems(Game::Poe1)?
        .into_iter()
        .map(|option| (option.name, option.is_support, option.color))
        .collect();
    assert_eq!(
        summary,
        [
            ("Added Fire Damage".to_owned(), true, "none".to_owned()),
            ("Arc".to_owned(), false, "int".to_owned()),
            ("Fireball".to_owned(), false, "int".to_owned()),
        ]
    );
    assert_eq!(state.list_gems(Game::Poe2)?, []);
    Ok(())
}
