//! Tests for the base item list command.

use pob_core::Game;
use serde_json::json;

use crate::tests::{test_bundle_internal, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn base(name: &str, item_type: &str, req_level: u32, hidden: bool) -> serde_json::Value {
    json!({
        "name": name, "item_type": item_type, "tags": [], "req_level": req_level,
        "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": hidden,
    })
}

#[test]
fn lists_sorted_visible_bases_of_the_requested_game() -> TestResult {
    let state = test_state();
    assert_eq!(
        state.list_base_items(Game::Poe1)?,
        [] as [pob_app::BaseItemOption; 0]
    );

    let mut bundle = test_bundle_internal(Game::Poe1)?;
    bundle.data.bases = serde_json::from_value(json!([
        base("Steel Ring", "Ring", 20, false),
        base("Hidden Helmet", "Helmet", 1, true),
        base("Iron Hat", "Helmet", 1, false),
        base("Coral Ring", "Ring", 1, false),
        base("Chaos Graft", "Graft", 1, false),
        base("Wooden Rod", "Fishing Rod", 1, false),
        base("Spike Trap", "TrapTool", 1, false)
    ]))?;
    state.lock()?.load_bundle(bundle);

    let names: Vec<_> = state
        .list_base_items(Game::Poe1)?
        .into_iter()
        .map(|option| (option.name, option.default_slot))
        .collect();
    assert_eq!(
        names,
        [
            ("Wooden Rod".to_owned(), Some("Weapon 1".to_owned())),
            ("Chaos Graft".to_owned(), Some("Graft 1".to_owned())),
            ("Iron Hat".to_owned(), Some("Helmet".to_owned())),
            ("Coral Ring".to_owned(), Some("Ring 1".to_owned())),
            ("Steel Ring".to_owned(), Some("Ring 1".to_owned())),
            ("Spike Trap".to_owned(), Some("Weapon 2".to_owned())),
        ]
    );
    assert_eq!(
        state.list_base_items(Game::Poe2)?,
        [] as [pob_app::BaseItemOption; 0]
    );
    Ok(())
}
