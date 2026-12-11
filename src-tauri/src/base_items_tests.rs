//! Tests for the base item and unique item list commands.

use pob_core::Game;
use serde_json::json;

use crate::tests::{test_bundle_internal, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn base(name: &str, item_type: &str, req_level: u32, hidden: bool) -> serde_json::Value {
    json!({
        "implicit_mod_types": [],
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
            ("Spike Trap".to_owned(), Some("Weapon 1".to_owned())),
        ]
    );
    assert_eq!(
        state.list_base_items(Game::Poe2)?,
        [] as [pob_app::BaseItemOption; 0]
    );
    Ok(())
}

#[test]
fn lists_sorted_uniques_of_the_requested_game() -> TestResult {
    let state = test_state();
    assert_eq!(state.list_uniques(Game::Poe1)?, []);

    let mut bundle = test_bundle_internal(Game::Poe1)?;
    bundle.data.uniques = serde_json::from_value(json!([
        {"name": "Taste of Hate", "base_name": "Sapphire Ring", "item_type": "Ring",
         "raw": "Rarity: UNIQUE\nTaste of Hate\nSapphire Ring"},
        {"name": "Headhunter", "base_name": "Leather Belt", "item_type": "Belt",
         "raw": "Rarity: UNIQUE\nHeadhunter\nLeather Belt"},
    ]))?;
    state.lock()?.load_bundle(bundle);

    let uniques = state.list_uniques(Game::Poe1)?;
    let names: Vec<_> = uniques
        .iter()
        .map(|u| (u.name.as_str(), u.default_slot.as_deref()))
        .collect();
    assert_eq!(
        names,
        [
            ("Headhunter", Some("Belt")),
            ("Taste of Hate", Some("Ring 1"))
        ]
    );
    assert!(uniques[0].raw.starts_with("Rarity: UNIQUE\n"));
    assert_eq!(state.list_uniques(Game::Poe2)?, []);
    Ok(())
}

#[test]
fn ranks_uniques_for_slot_by_stat_impact_with_filters() -> TestResult {
    let state = test_state();
    state.import_build(
        "<PathOfBuilding><Build level=\"50\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding>",
    )?;
    let mut bundle = test_bundle_internal(Game::Poe1)?;
    bundle.data.uniques = serde_json::from_value(json!([
        {"name": "Small Life Belt", "base_name": "Leather Belt", "item_type": "Belt",
         "raw": "Rarity: UNIQUE\nSmall Life Belt\nLeather Belt\nImplicits: 0\n+20 to maximum Life"},
        {"name": "Big Life Belt", "base_name": "Leather Belt", "item_type": "Belt",
         "raw": "Rarity: UNIQUE\nBig Life Belt\nLeather Belt\nImplicits: 0\n+100 to maximum Life"},
        {"name": "Some Ring", "base_name": "Steel Ring", "item_type": "Ring",
         "raw": "Rarity: UNIQUE\nSome Ring\nSteel Ring\nImplicits: 0\n+200 to maximum Life"}
    ]))?;
    state.lock()?.load_bundle(bundle);

    let ranked = state.rank_uniques_for_slot("Belt", pob_app::ItemRankStat::Life, None, None)?;
    assert_eq!(ranked.slot, "Belt");
    assert_eq!(ranked.stat, pob_app::ItemRankStat::Life);
    let names: Vec<_> = ranked.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Big Life Belt", "Small Life Belt"]);
    assert!(ranked.entries[0].delta > ranked.entries[1].delta);

    let filtered = state.rank_uniques_for_slot(
        "Belt",
        pob_app::ItemRankStat::Life,
        Some("Belt"),
        Some("small"),
    )?;
    assert_eq!(filtered.entries.len(), 1);
    assert_eq!(filtered.entries[0].name, "Small Life Belt");

    assert!(
        state
            .rank_uniques_for_slot("NotASlot", pob_app::ItemRankStat::Life, None, None)
            .is_err()
    );
    Ok(())
}
