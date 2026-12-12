//! Tests for the gem browser and skill part edits.

use pob_core::Game;
use serde_json::json;

use super::*;
use crate::edit_tests::{doc, state_with};
use crate::tests::bundle;

type Failure = Box<dyn std::error::Error>;

fn gem(name: &str, support: bool, req: [u32; 3], max_level: u32) -> serde_json::Value {
    json!({
        "additional_granted_effect_ids": [], "granted_effect_display_order": [], "listing": "listed",
        "id": format!("Gems/{name}{support}"), "game_id": format!("Gems/{name}{support}"),
        "name": name, "granted_effect_id": format!("{name}Id"), "tags": ["fire", "spell"],
        "req_str": req[0], "req_dex": req[1], "req_int": req[2],
        "natural_max_level": max_level, "is_lineage": false, "is_support": support,
    })
}

fn loaded_state() -> Result<AppState, Failure> {
    let mut game_bundle = bundle(Game::Poe1)?;
    game_bundle.data.gems = serde_json::from_value(json!([
        gem("Fireball", false, [0, 0, 100], 20),
        gem("Added Fire Damage", true, [0, 0, 100], 5),
        gem("Cleave", false, [60, 40, 0], 0),
        gem("Spectral Throw", false, [0, 100, 0], 99),
        gem("Hybrid", false, [50, 50, 0], 20),
        gem("Detonate Dead", false, [0, 0, 0], 20),
        gem("Fireball", false, [0, 0, 100], 20),
        gem("Fireball", true, [0, 0, 100], 1)
    ]))?;
    let mut state = AppState::default();
    state.load_bundle(game_bundle);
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
    assert_eq!(AppState::default().list_gems(Game::Poe1), []);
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
    let mut game_bundle = bundle(Game::Poe1)?;
    game_bundle.data.gems = serde_json::from_value(json!([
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
    let mut state = AppState::default();
    state.load_bundle(game_bundle);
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
    let mut game_bundle = bundle(Game::Poe2)?;
    game_bundle.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test", "gems": gems, "skills": skills,
    })))?;
    let mut state = AppState::default();
    state.load_bundle(game_bundle);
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

const TORNADO_BUILD: &str = r#"<PathOfBuilding><Build level="30" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true">
<Gem nameSpec="Tornado Shot" skillId="TornadoShot" level="20"/>
<Gem nameSpec="Spark" level="20"/>
</Skill></SkillSet></Skills></PathOfBuilding>"#;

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

fn part_gem(name: &str, skill_id: &str) -> serde_json::Value {
    json!({
        "additional_granted_effect_ids": [], "granted_effect_display_order": [], "listing": "listed",
        "id": format!("Gems/{name}"), "name": name, "granted_effect_id": skill_id,
        "tags": [], "req_str": 0, "req_dex": 0, "req_int": 0,
        "natural_max_level": 20, "is_lineage": false, "is_support": false,
    })
}

fn state_with_parts() -> Result<AppState, Failure> {
    let mut game_bundle = bundle(Game::Poe1)?;
    game_bundle.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test", "bases": [],
        "gems": [part_gem("Tornado Shot", "TornadoShot"), part_gem("Spark", "Spark")],
        "skills": [skill("TornadoShot", 3), skill("Spark", 0)],
    })))?;
    let mut state = state_with(TORNADO_BUILD)?;
    state.load_bundle(game_bundle);
    Ok(state)
}

fn skill_parts(state: &AppState) -> Result<Vec<Option<u32>>, AppError> {
    Ok(doc(state)?.skill_sets[0].groups[0]
        .gems
        .iter()
        .map(|gem| gem.skill_part)
        .collect())
}

#[test]
fn part_count_comes_from_the_skill_of_the_gem() -> Result<(), Failure> {
    let state = state_with_parts()?;
    let data = &state.bundle(Game::Poe1).ok_or("no bundle")?.data;
    let counts: Vec<u32> = doc(&state)?.skill_sets[0].groups[0]
        .gems
        .iter()
        .map(|gem| gem_part_count(data, gem))
        .collect();
    // Tornado Shot resolves by skill id, Spark by gem name.
    assert_eq!(counts, [3, 0]);
    Ok(())
}

#[test]
fn set_gem_skill_part_validates_and_undoes() -> Result<(), Failure> {
    let mut state = state_with_parts()?;
    state.set_gem_skill_part(0, 0, 2)?;
    assert_eq!(skill_parts(&state)?, [Some(2), None]);

    for part in [0, 4] {
        assert!(matches!(
            state.set_gem_skill_part(0, 0, part),
            Err(AppError::InvalidInput(_))
        ));
    }
    assert!(matches!(
        state.set_gem_skill_part(0, 5, 1),
        Err(AppError::NotFound(_))
    ));
    assert!(matches!(
        state.set_gem_skill_part(9, 0, 1),
        Err(AppError::NotFound(_))
    ));
    assert_eq!(skill_parts(&state)?, [Some(2), None]);

    state.set_gem_skill_part(0, 0, 3)?;
    state.undo()?;
    assert_eq!(skill_parts(&state)?, [Some(2), None]);
    state.undo()?;
    assert_eq!(skill_parts(&state)?, [None, None]);
    state.redo()?;
    assert_eq!(skill_parts(&state)?, [Some(2), None]);
    Ok(())
}

#[test]
fn set_gem_skill_part_rejects_parts_of_a_skill_with_at_most_one_part() -> Result<(), Failure> {
    // Spark has part count 0. A single-part skill behaves the same way.
    let mut state = state_with_parts()?;
    assert!(matches!(
        state.set_gem_skill_part(0, 1, 7),
        Err(AppError::InvalidInput(_))
    ));
    state.set_gem_skill_part(0, 1, 1)?;
    assert_eq!(skill_parts(&state)?, [None, Some(1)]);

    let mut game_bundle = bundle(Game::Poe1)?;
    game_bundle.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test", "bases": [],
        "gems": [part_gem("Tornado Shot", "TornadoShot"), part_gem("Spark", "Spark")],
        "skills": [skill("TornadoShot", 1), skill("Spark", 1)],
    })))?;
    state.load_bundle(game_bundle);
    assert!(matches!(
        state.set_gem_skill_part(0, 0, 2),
        Err(AppError::InvalidInput(_))
    ));
    state.set_gem_skill_part(0, 0, 1)?;
    assert_eq!(skill_parts(&state)?, [Some(1), Some(1)]);
    Ok(())
}

#[test]
fn set_gem_skill_part_without_game_data_accepts_any_positive_part() -> Result<(), Failure> {
    let mut state = state_with(TORNADO_BUILD)?;
    state.set_gem_skill_part(0, 0, 7)?;
    assert_eq!(skill_parts(&state)?, [Some(7), None]);
    assert!(matches!(
        state.set_gem_skill_part(0, 0, 0),
        Err(AppError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn exported_xml_keeps_the_edited_skill_part() -> Result<(), Failure> {
    let mut state = state_with_parts()?;
    state.set_gem_skill_part(0, 0, 2)?;
    let exported = state.export_build_xml()?;
    assert!(exported.contains("skillPart=\"2\""), "{exported}");
    Ok(())
}

#[test]
fn item_skill_with_colliding_gem_name_skips_gem_color_fallback() -> Result<(), Failure> {
    let mut game_bundle = bundle(Game::Poe1)?;
    let mut cry_gem = gem("Intimidating Cry", false, [100, 0, 0], 20);
    cry_gem["granted_effect_id"] = json!("IntimidatingCry");
    let mut item_skill = skill("CatsStealthTriggeredIntimidatingCry", 0);
    item_skill["name"] = json!("Intimidating Cry");
    game_bundle.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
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
    assert_eq!(gem_spec_color(&game_bundle.data, &item_spec), None);
    assert_eq!(
        gem_spec_color(&game_bundle.data, &stale_gem_id_item_spec),
        None
    );
    assert_eq!(gem_spec_color(&game_bundle.data, &gem_spec), Some("str"));
    Ok(())
}
