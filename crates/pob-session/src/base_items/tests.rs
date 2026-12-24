//! Tests for the base item and unique item list commands.

use pob_build::{CancelToken, RankingPlace};
use pob_core::Game;
use serde_json::json;

use crate::tests::{test_data_internal, test_data_with_bases, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn base(name: &str, item_type: &str, req_level: u32, hidden: bool) -> serde_json::Value {
    json!({
        "implicit_mod_types": [],
        "name": name, "item_type": item_type, "tags": [], "req_level": req_level,
        "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": hidden, "granted_skills_have_no_reservation": false,
    })
}

#[test]
fn lists_sorted_visible_bases_of_the_requested_game() -> TestResult {
    let state = test_state();
    assert_eq!(
        state.list_base_items(Game::Poe1)?,
        [] as [pob_build::BaseItemOption; 0]
    );

    let mut game_data = test_data_internal(Game::Poe1)?;
    game_data.data.bases = serde_json::from_value(json!([
        base("Steel Ring", "Ring", 20, false),
        base("Hidden Helmet", "Helmet", 1, true),
        base("Iron Hat", "Helmet", 1, false),
        base("Coral Ring", "Ring", 1, false),
        base("Chaos Graft", "Graft", 1, false),
        base("Wooden Rod", "Fishing Rod", 1, false)
    ]))?;
    state.lock()?.load_game_data(game_data);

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
        ]
    );
    assert_eq!(
        state.list_base_items(Game::Poe2)?,
        [] as [pob_build::BaseItemOption; 0]
    );
    Ok(())
}

#[test]
fn lists_sorted_uniques_of_the_requested_game() -> TestResult {
    let state = test_state();
    assert_eq!(state.list_uniques(Game::Poe1)?, []);

    let mut game_data = test_data_internal(Game::Poe1)?;
    game_data.data.uniques = serde_json::from_value(json!([
        {"name": "Taste of Hate", "base_name": "Sapphire Ring", "item_type": "Ring",
         "raw": "Rarity: UNIQUE\nTaste of Hate\nSapphire Ring",
         "league": null, "source": null, "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0},
        {"name": "Headhunter", "base_name": "Leather Belt", "item_type": "Belt",
         "raw": "Rarity: UNIQUE\nHeadhunter\nLeather Belt",
         "league": null, "source": null, "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0},
    ]))?;
    state.lock()?.load_game_data(game_data);

    let uniques = state.list_uniques(Game::Poe1)?;
    let names: Vec<_> = uniques
        .iter()
        .map(|u| (u.item.name.as_str(), u.default_slot.as_deref()))
        .collect();
    assert_eq!(
        names,
        [
            ("Headhunter", Some("Belt")),
            ("Taste of Hate", Some("Ring 1"))
        ]
    );
    assert!(uniques[0].item.raw.starts_with("Rarity: UNIQUE\n"));
    assert_eq!(state.list_uniques(Game::Poe2)?, []);
    Ok(())
}

#[test]
fn ranks_items_by_the_change_of_a_stat() -> TestResult {
    let state = test_state();
    state.import_build(
        "<PathOfBuilding><Build level=\"50\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding>",
    )?;
    state.lock()?.load_game_data(test_data_with_bases(
        Game::Poe1,
        &[("Leather Belt", "Belt")],
    )?);
    let belt = |life: u32| format!("Rarity: UNIQUE\nBelt\nLeather Belt\n+{life} to maximum Life");
    let rank = |place| {
        let texts = vec![belt(20), belt(100)];
        let ranking = state.rank_items(&["Life"], texts, place, &CancelToken::new());
        ranking.map(|ranking| ranking.changes)
    };
    assert_eq!(
        rank(RankingPlace::Fitting(None))?,
        [[Some(20.0)], [Some(100.0)]]
    );
    assert_eq!(
        rank(RankingPlace::Fitting(Some("Ring 1".to_owned())))?,
        [[None], [None]]
    );
    Ok(())
}
