//! Tests for the gem browser.

use pob_core::Game;
use serde_json::json;

use super::*;
use crate::tests::game_data;

type Failure = Box<dyn std::error::Error>;

fn gem(name: &str, support: bool, req: [u32; 3], max_level: u32) -> serde_json::Value {
    json!({
        "additional_granted_effect_ids": [], "granted_effect_display_order": [], "listing": "listed",
        "id": format!("Gems/{name}{support}"), "game_id": format!("Gems/{name}{support}"),
        "name": name, "granted_effect_id": format!("{name}Id"), "tags": ["fire", "spell"],
        "req_str": req[0], "req_dex": req[1], "req_int": req[2],
        "natural_max_level": max_level, "tag_string": "", "is_lineage": false, "is_support": support,
    })
}

fn loaded_state() -> Result<BuildState, Failure> {
    let mut game_data = game_data(Game::Poe1)?;
    game_data.data.gems = serde_json::from_value(json!([
        gem("Fireball", false, [0, 0, 100], 20),
        gem("Added Fire Damage", true, [0, 0, 100], 5),
        gem("Cleave", false, [60, 40, 0], 0),
        gem("Spectral Throw", false, [0, 100, 0], 99),
        gem("Hybrid", false, [50, 50, 0], 20),
        gem("Detonate Dead", false, [0, 0, 0], 20),
        gem("Fireball", false, [0, 0, 100], 20),
        gem("Fireball", true, [0, 0, 100], 1)
    ]))?;
    let mut state = BuildState::default();
    state.load_game_data(game_data);
    Ok(state)
}

#[test]
fn lists_sorted_and_deduplicated_gems() -> Result<(), Failure> {
    let state = loaded_state()?;
    let summary: Vec<_> = state
        .list_gems(Game::Poe1)
        .iter()
        .map(|g| (g.name.clone(), g.is_support))
        .collect();
    let expected = [
        ("Added Fire Damage", true),
        ("Cleave", false),
        ("Detonate Dead", false),
        ("Fireball", false),
        ("Fireball", true),
        ("Hybrid", false),
        ("Spectral Throw", false),
    ];
    assert_eq!(
        summary,
        expected.map(|(name, support)| (name.to_owned(), support))
    );
    Ok(())
}

#[test]
fn classifies_color_default_level_and_tags() -> Result<(), Failure> {
    let state = loaded_state()?;
    let options = state.list_gems(Game::Poe1);
    let find = |name: &str| options.iter().find(|g| g.name == name);
    let color = |name: &str| find(name).map(|g| g.color.as_str());
    assert_eq!(color("Fireball"), Some("int"));
    assert_eq!(color("Cleave"), Some("str"));
    assert_eq!(color("Spectral Throw"), Some("dex"));
    assert_eq!(color("Hybrid"), Some("none"));
    assert_eq!(color("Detonate Dead"), Some("none"));
    assert_eq!(find("Cleave").map(|g| g.default_level), Some(1));
    assert_eq!(find("Spectral Throw").map(|g| g.default_level), Some(40));
    assert_eq!(find("Added Fire Damage").map(|g| g.default_level), Some(5));
    assert_eq!(
        find("Fireball").map(|g| g.tags.clone()),
        Some(vec!["fire".to_owned(), "spell".to_owned()])
    );
    Ok(())
}

#[test]
fn is_empty_when_the_game_is_not_loaded() -> Result<(), Failure> {
    let state = loaded_state()?;
    assert_eq!(state.list_gems(Game::Poe2), []);
    assert_eq!(BuildState::default().list_gems(Game::Poe1), []);
    Ok(())
}

#[test]
fn legacy_gems_are_in_the_gem_list_and_hidden_gems_are_not() -> Result<(), Failure> {
    let listed = |name: &str, id: &str, listing: &str| {
        let mut gem = gem(name, true, [0, 0, 100], 5);
        gem["id"] = json!(id);
        gem["granted_effect_id"] = json!(id);
        gem["listing"] = json!(listing);
        gem
    };
    let mut game_data = game_data(Game::Poe1)?;
    game_data.data.gems = serde_json::from_value(json!([
        listed("Cold Penetration", "AnOldColdPenetration", "legacy"),
        listed("Cold Penetration", "ColdPenetration", "listed"),
        listed(
            "Awakened Cold Penetration",
            "AwakenedColdPenetration",
            "legacy"
        ),
        listed("Imbued Only", "ImbuedOnly", "imbued"),
        listed("Item Only", "ItemOnly", "hidden"),
    ]))?;
    let mut state = BuildState::default();
    state.load_game_data(game_data);
    let gems = state.list_gems(Game::Poe1);
    let gems: Vec<_> = gems
        .iter()
        .map(|gem| (gem.skill_id.as_str(), gem.listing, gem.can_imbue))
        .collect();
    assert_eq!(
        gems,
        [
            ("AwakenedColdPenetration", GemListing::Legacy, false),
            ("ColdPenetration", GemListing::Listed, true),
            ("ImbuedOnly", GemListing::Imbued, true),
        ]
    );
    Ok(())
}

/// `GemSelectControl:FilterSupport` (`PoE` 2) reads `isLineage` of the granted skill, which the
/// gem exports, not the `lineage` gem tag: Bhatair's Vengeance and Zarokh's Revolt have no such
/// tag.
#[test]
fn a_poe2_support_is_lineage_when_its_granted_skill_is() -> Result<(), Failure> {
    let supports = [
        (
            "Bhatair's Vengeance",
            "SupportBhatairsVengeancePlayer",
            true,
        ),
        ("Zarokh's Revolt", "SupportZarokhsRevoltPlayer", true),
        ("Martial Tempo", "SupportMartialTempoPlayer", false),
    ];
    let mut skills = Vec::new();
    let mut gems = Vec::new();
    for (name, id, lineage) in supports {
        let mut skill = edits_tests::support_skill(id, "Attack");
        skill["name"] = json!(name);
        skills.push(skill);
        let mut gem = edits_tests::active_gem(name, id);
        gem["is_support"] = json!(true);
        gem["is_lineage"] = json!(lineage);
        gem["tags"] = json!(["support", "attack"]);
        gems.push(gem);
    }
    let mut game_data = game_data(Game::Poe2)?;
    game_data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test", "gems": gems, "skills": skills,
    })))?;
    let mut state = BuildState::default();
    state.load_game_data(game_data);
    let gems = state.list_gems(Game::Poe2);
    let lineage: Vec<_> = gems
        .iter()
        .map(|gem| (gem.name.as_str(), gem.is_exceptional))
        .collect();
    assert_eq!(
        lineage,
        [
            ("Bhatair's Vengeance", true),
            ("Martial Tempo", false),
            ("Zarokh's Revolt", true),
        ]
    );
    Ok(())
}

fn skill(id: &str, part_count: usize) -> serde_json::Value {
    json!({
        "id": id, "name": id, "is_support": false, "cast_time": 1.0,
        "skill_types": [], "require_skill_types": [], "add_skill_types": [],
        "exclude_skill_types": [], "levels": [],
        "stat_sets": [{
            "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
            "stat_keys": [], "constant_stats": [], "stat_map": {}, "levels": [], "base_flags": [],
        }],
        "quality_stats": [], "alt_quality_stats": [],
        "parts": vec![json!({ "name": "", "flags": {} }); part_count],
    })
}

#[test]
fn item_skill_with_colliding_gem_name_skips_gem_color_fallback() -> Result<(), Failure> {
    let mut game_data = game_data(Game::Poe1)?;
    let mut cry_gem = gem("Intimidating Cry", false, [100, 0, 0], 20);
    cry_gem["granted_effect_id"] = json!("IntimidatingCry");
    let mut item_skill = skill("CatsStealthTriggeredIntimidatingCry", 0);
    item_skill["name"] = json!("Intimidating Cry");
    game_data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test", "bases": [],
        "gems": [cry_gem],
        "skills": [skill("IntimidatingCry", 0), item_skill],
    })))?;
    let item_spec = GemSpec {
        name_spec: "Intimidating Cry".to_owned(),
        gem_id: None,
        skill_id: Some("CatsStealthTriggeredIntimidatingCry".to_owned()),
        ..GemSpec::default()
    };
    let stale_gem_id_item_spec = GemSpec {
        name_spec: "Intimidating Cry".to_owned(),
        gem_id: Some("Gems/StaleOrRemoved".to_owned()),
        skill_id: Some("CatsStealthTriggeredIntimidatingCry".to_owned()),
        ..GemSpec::default()
    };
    let gem_spec = GemSpec {
        name_spec: "Intimidating Cry".to_owned(),
        gem_id: None,
        skill_id: Some("IntimidatingCry".to_owned()),
        ..GemSpec::default()
    };
    assert_eq!(gem_spec_color(&game_data.data, &item_spec), None);
    assert_eq!(
        gem_spec_color(&game_data.data, &stale_gem_id_item_spec),
        None
    );
    assert_eq!(gem_spec_color(&game_data.data, &gem_spec), Some("str"));
    Ok(())
}
