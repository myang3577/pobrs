//! Tests for the desktop command that sets the imbued support of a skill group.

use pob_core::Game;
use serde_json::json;

use crate::tests::{loaded_state, test_data_internal};

type TestResult = Result<(), Box<dyn std::error::Error>>;

pub(super) fn gem_of(name: &str, is_support: bool) -> serde_json::Value {
    json!({
        "additional_granted_effect_ids": [],
        "id": format!("Gems/{name}"), "name": name, "granted_effect_id": format!("{name}Id"),
        "tags": [], "req_str": 0, "req_dex": 0, "req_int": 0,
        "natural_max_level": 20, "is_support": is_support,
    })
}

pub(super) fn skill_of(name: &str, is_support: bool) -> serde_json::Value {
    json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": format!("{name}Id"), "name": name, "is_support": is_support,
        "skill_types": [], "require_skill_types": [], "add_skill_types": [],
        "exclude_skill_types": [], "levels": [],
        "stat_sets": [{
            "base_flags": [], "stat_keys": [], "constant_stats": [], "levels": [], "stat_map": {}
        }],
    })
}

/// A loaded state whose game data has one support gem and one active gem.
fn state_with_gems() -> Result<crate::BuildSession, Box<dyn std::error::Error>> {
    let state = loaded_state()?;
    let mut game_data = test_data_internal(Game::Poe1)?;
    game_data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "bases": [], "upstream_commit": "test", "game": "poe1",
        "gems": [gem_of("Arrogance Support", true), gem_of("Cleave", false)],
        "skills": [skill_of("Arrogance Support", true), skill_of("Cleave", false)],
    })))?;
    state.lock()?.load_game_data(game_data);
    Ok(state)
}

#[test]
fn imbued_support_is_set_cleared_and_undone() -> TestResult {
    let state = state_with_gems()?;
    let before = state.build_view()?.ok_or("missing view")?;
    assert_eq!(before.skills[0].imbued_support, None);

    // The name matches without the " Support" suffix, and the gem name replaces it.
    let set = state.set_imbued_support(0, Some("  Arrogance ".to_owned()))?;
    assert_eq!(
        set.skills[0].imbued_support.as_deref(),
        Some("Arrogance Support")
    );
    assert!(set.session.can_undo);

    let cleared = state.set_imbued_support(0, None)?;
    assert_eq!(cleared.skills[0].imbued_support, None);

    let undone = state.undo_build()?;
    assert_eq!(
        undone.skills[0].imbued_support.as_deref(),
        Some("Arrogance Support")
    );
    let redone = state.redo_build()?;
    assert_eq!(redone.skills[0].imbued_support, None);
    Ok(())
}

#[test]
fn imbued_support_rejects_bad_names_and_groups() -> TestResult {
    let state = state_with_gems()?;
    let active_gem = state.set_imbued_support(0, Some("Cleave".to_owned()));
    assert!(active_gem.is_err_and(|message| message.to_string().contains("not a support gem")));
    assert!(
        state
            .set_imbued_support(5, Some("Arrogance".to_owned()))
            .is_err()
    );

    state.add_skill_group(None, None)?;
    let no_slot = state.set_imbued_support(1, Some("Arrogance".to_owned()));
    assert!(no_slot.is_err_and(|message| message.to_string().contains("slot")));
    let view = state.build_view()?.ok_or("missing view")?;
    assert_eq!(
        view.skills[0].imbued_support, None,
        "failed edits change nothing"
    );
    Ok(())
}

#[test]
fn skill_group_view_has_no_generated_group_that_nothing_grants() -> TestResult {
    let state = state_with_gems()?;
    state.add_skill_group(Some("Plain".to_owned()), None)?;
    let view = state.build_view()?.ok_or("missing view")?;
    assert!(view.skills.iter().all(|group| group.source.is_none()));

    state.import_build(
        r#"<PathOfBuilding><Build level="30" className="Marauder"/>
<Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" ascendClassId="0" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1">
<Skill source="Item:1" slot="Ring 1" enabled="true"><Gem nameSpec="Cleave" level="20" enabled="true"/></Skill>
<Skill enabled="true"><Gem nameSpec="Cleave" level="20" enabled="true"/></Skill>
</SkillSet></Skills></PathOfBuilding>"#,
    )?;
    let view = state.build_view()?.ok_or("missing view")?;
    let sources: Vec<Option<&str>> = view
        .skills
        .iter()
        .map(|group| group.source.as_deref())
        .collect();
    // The build has no item 1, so upstream removes its group (`CalcSetup.lua:1607-1620`).
    assert_eq!(sources, vec![None]);
    Ok(())
}
