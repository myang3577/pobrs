//! `search_data` over the game data of the game of a session.

use serde_json::{Value, json};

use super::{Fixture, TestResult, no_tables};
use crate::tools::ToolError;
use crate::tools::search::{SearchKind, SearchParams, SearchResults};

/// Game data tables with one gem, one base, two uniques, and two item modifiers.
fn tables() -> Value {
    let unique = |name: &str| {
        json!({"name": name, "base_name": "Leather Belt", "item_type": "Belt",
            "raw": format!("Rarity: UNIQUE\n{name}\nLeather Belt"), "league": null,
            "source": null, "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0})
    };
    let affix = |id: &str, name: &str, line: &str| {
        json!({"id": id, "affix_type": "prefix", "source": "explicit", "affix_name": name,
            "lines": [line], "level": 1, "group": id, "mod_tags": [], "weight_keys": [],
            "weight_vals": []})
    };
    json!({
        "bases": [{"name": "Leather Belt", "item_type": "Belt", "tags": [],
            "implicit_mod_types": [], "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0,
            "hidden": false, "granted_skills_have_no_reservation": false}],
        "gems": [{"id": "Metadata/Cleave", "name": "Cleave", "granted_effect_id": "Cleave",
            "tags": ["attack"], "additional_granted_effect_ids": [], "req_str": 0, "req_dex": 0,
            "req_int": 0, "natural_max_level": 20, "is_support": false}],
        "skills": [pob_fixtures::level_one_spell_skill(
            "Cleave", false, &json!([]), &json!([]), &json!({}),
        )],
        "uniques": [unique("Headhunter"), unique("Mageblood")],
        "item_affixes": [
            affix("Life1", "Hale", "+(10-19) to maximum Life"),
            affix("Mana1", "Beryl", "+(15-19) to maximum Mana"),
        ],
    })
}

fn search(
    fixture: &Fixture,
    session: &str,
    kind: SearchKind,
    query: &str,
) -> Result<SearchResults, ToolError> {
    let params = SearchParams {
        session: session.to_owned(),
        kind,
        query: query.to_owned(),
        limit: None,
    };
    Ok(fixture.tools.search_data(&params)?.data)
}

fn names(results: &SearchResults) -> Vec<&str> {
    results
        .results
        .iter()
        .map(|hit| hit.name.as_str())
        .collect()
}

#[test]
fn each_kind_searches_its_table_ignoring_case() -> TestResult {
    let fixture = Fixture::new("mcp_search")?;
    fixture.load_poe1_data(tables())?;
    let window = fixture.open_window_build()?;

    let gems = search(&fixture, &window, SearchKind::Gem, "cLEAVE")?;
    assert_eq!(names(&gems), ["Cleave"]);
    assert_eq!(gems.results[0].category, "active");
    let uniques = search(&fixture, &window, SearchKind::Unique, "belt")?;
    assert_eq!(names(&uniques), ["Headhunter", "Mageblood"]);
    assert_eq!(
        uniques.results[0].lines,
        ["Rarity: UNIQUE", "Headhunter", "Leather Belt"]
    );
    let bases = search(&fixture, &window, SearchKind::Base, "leather")?;
    assert_eq!(names(&bases), ["Leather Belt"]);
    let nodes = search(&fixture, &window, SearchKind::Node, "strength")?;
    assert_eq!(names(&nodes), ["Brute"]);
    assert_eq!(nodes.results[0].id.as_deref(), Some("2"));
    let mods = search(&fixture, &window, SearchKind::Mod, "maximum life")?;
    assert_eq!(names(&mods), ["Hale"]);
    assert_eq!(mods.results[0].category, "prefix (explicit), level 1");
    Ok(())
}

#[test]
fn a_limit_truncates_the_results() -> TestResult {
    let fixture = Fixture::new("mcp_search_limit")?;
    fixture.load_poe1_data(tables())?;
    let window = fixture.open_window_build()?;
    let params = SearchParams {
        session: window,
        kind: SearchKind::Unique,
        query: String::new(),
        limit: Some(1),
    };
    let results = fixture.tools.search_data(&params)?.data;
    assert_eq!(names(&results), ["Headhunter"]);
    assert!(results.truncated);
    let all = search(&fixture, &params.session, SearchKind::Unique, "")?;
    assert!(!all.truncated);
    Ok(())
}

#[test]
fn a_search_needs_the_game_data() -> TestResult {
    let fixture = Fixture::new("mcp_search_no_data")?;
    let window = fixture.open_window_build()?;
    for kind in [SearchKind::Gem, SearchKind::Node, SearchKind::Mod] {
        assert!(matches!(
            search(&fixture, &window, kind, "a"),
            Err(ToolError::NoGameData(_))
        ));
    }
    fixture.load_poe1_data(no_tables())?;
    assert!(
        search(&fixture, &window, SearchKind::Gem, "a")?
            .results
            .is_empty()
    );
    Ok(())
}
