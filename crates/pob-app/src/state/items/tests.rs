//! Regression tests for item text, flask/charm toggling, and gem removal state adjustments.

use pob_core::Game;
use serde_json::json;

use crate::edit_tests::{doc, state_with};
use crate::{AppError, GameBundle, GemPick};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn skill_json(id: &str, name: &str, is_support: bool) -> serde_json::Value {
    json!({
        "id": id,
        "name": name,
        "is_support": is_support,
        "cast_time": if is_support { serde_json::Value::Null } else { json!(0.6) },
        "base_effectiveness": null,
        "incremental_effectiveness": null,
        "damage_effectiveness": null,
        "skill_types": [],
        "require_skill_types": [],
        "add_skill_types": [],
        "exclude_skill_types": [],
        "levels": [],
        "stat_sets": [{
            "label": null,
            "base_effectiveness": null,
            "incremental_effectiveness": null,
            "constant_stats": [],
            "stat_keys": [],
            "base_flags": [],
            "stat_map": {},
            "levels": []
        }],
        "quality_stats": [],
        "alt_quality_stats": []
    })
}

fn gem_json(id: &str, name: &str, skill_id: &str, is_support: bool) -> serde_json::Value {
    json!({
        "id": id,
        "name": name,
        "granted_effect_id": skill_id,
        "secondary_granted_effect_id": null,
        "additional_granted_effect_ids": [],
        "tags": [],
        "req_str": 0,
        "req_dex": 0,
        "req_int": 10,
        "natural_max_level": 20,
        "is_support": is_support
    })
}

fn poe2_skill_bundle() -> Result<GameBundle, Box<dyn std::error::Error>> {
    let mut bundle = crate::tests::bundle(Game::Poe2)?;
    let (skill, gem) = (skill_json, gem_json);
    let mut multi_gem = gem("GemMulti", "Multi", "SparkPlayer", false);
    multi_gem["additional_granted_effect_ids"] = json!(["ArcPlayer"]);
    bundle.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": Game::Poe2,
        "upstream_commit": "test",
        "bases": [],
        "gems": [
            gem("GemSpark", "Spark", "SparkPlayer", false),
            gem("GemArc", "Arc", "ArcPlayer", false),
            gem("GemArcaneSurge", "Arcane Surge Support", "ArcaneSurgePlayer", true),
            multi_gem
        ],
        "skills": [
            skill("SparkPlayer", "Spark", false),
            skill("ArcPlayer", "Arc", false),
            skill("ArcaneSurgePlayer", "Arcane Surge", true)
        ]
    })))?;
    Ok(bundle)
}

#[test]
fn toggle_flask_allows_poe2_charms_and_rejects_extra_flasks() -> TestResult {
    let xml = r#"<PathOfBuilding2><Build level="10" className="Sorceress"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Items activeItemSet="1">
  <Item id="1">Rarity: NORMAL
Life Flask</Item>
  <Item id="2">Rarity: MAGIC
Thawing Charm</Item>
  <ItemSet id="1">
    <Slot name="Flask 1" itemId="1" active="true"/>
    <Slot name="Charm 1" itemId="2" active="false"/>
  </ItemSet>
</Items></PathOfBuilding2>"#;
    let mut state = state_with(xml)?;

    assert!(!state.toggle_flask("Flask 1")?);
    assert!(state.toggle_flask("Charm 1")?);
    assert!(doc(&state)?.item_sets[0].slots[1].active);

    for invalid in ["Flask 3", "Tincture 1", "Ring 1"] {
        assert!(matches!(
            state.toggle_flask(invalid),
            Err(AppError::InvalidInput(_))
        ));
    }
    for missing in ["Flask 2", "Charm 2", "Charm 3"] {
        assert!(matches!(
            state.toggle_flask(missing),
            Err(AppError::NotFound(_))
        ));
    }
    Ok(())
}

/// A `PoE` 2 build with one group of the gems `names`, whose main active skill is the second.
fn one_group_state(names: &[&str]) -> Result<crate::AppState, Box<dyn std::error::Error>> {
    let gems: Vec<String> = (names.iter())
        .map(|name| {
            let id = name.trim_end_matches(" Support").replace(' ', "");
            format!(r#"<Gem nameSpec="{name}" skillId="{id}Player" enabled="true"/>"#)
        })
        .collect();
    let gems = gems.concat();
    let xml = format!(
        r#"<PathOfBuilding2><Build level="10" className="Sorceress" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true" mainActiveSkill="2">{gems}
</Skill></SkillSet></Skills></PathOfBuilding2>"#
    );
    let mut state = state_with(&xml)?;
    state.load_bundle(poe2_skill_bundle()?);
    Ok(state)
}

/// Turning off the gem of the main active skill limits the index to the skills of the group, as
/// the calculation of upstream does (`CalcSetup.lua:2450-2452`).
#[test]
fn toggle_gem_limits_main_active_skill_to_the_skills_of_the_group() -> TestResult {
    let mut state = one_group_state(&["Spark", "Arc"])?;
    let main = |state: &crate::AppState| -> Result<u32, Box<dyn std::error::Error>> {
        Ok(doc(state)?.skill_sets[0].groups[0].main_active_skill)
    };

    state.toggle_gem(0, 1)?;
    assert_eq!(main(&state)?, 1);
    // Turning the gem on again keeps the limited index.
    state.toggle_gem(0, 1)?;
    assert_eq!(main(&state)?, 1);
    Ok(())
}

#[test]
fn remove_gem_adjusts_main_active_skill_and_handles_last_gem() -> TestResult {
    let mut state = one_group_state(&["Spark", "Arcane Surge Support", "Arc"])?;

    // Removing a support gem keeps main_active_skill pointing at the 2nd active (Arc).
    state.remove_gem(0, 1)?;
    let group = &doc(&state)?.skill_sets[0].groups[0];
    assert_eq!((group.main_active_skill, group.gems.len()), (2, 2));

    // Removing the first active shifts main_active_skill down from 2 to 1 (still Arc).
    state.remove_gem(0, 0)?;
    let group = &doc(&state)?.skill_sets[0].groups[0];
    assert_eq!((group.main_active_skill, group.gems.len()), (1, 1));
    assert_eq!(group.gems[0].name_spec, "Arc");

    // Removing the last gem leaves the group empty with main_active_skill == 1.
    state.remove_gem(0, 0)?;
    let group = &doc(&state)?.skill_sets[0].groups[0];
    assert_eq!(group.gems, [] as [pob_core::build_xml::GemSpec; 0]);
    assert_eq!(group.main_active_skill, 1);

    state.undo()?;
    state.undo()?;
    let restored = &doc(&state)?.skill_sets[0].groups[0];
    assert_eq!((restored.main_active_skill, restored.gems.len()), (2, 2));
    Ok(())
}

#[test]
fn update_item_text_clears_stale_mod_ranges_and_variants_when_structure_changes() -> TestResult {
    let xml = r#"<PathOfBuilding><Build level="60" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Items activeItemSet="1">
<Item id="9" variant="1" variantAlt="2">Rarity: UNIQUE
Test Belt
Leather Belt
Variant: Pre-nerf
Variant: Current
+15 to Armour<ModRange id="1" range="0.4"/>
+35 to maximum Life<ModRange id="2" range="0.9"/></Item>
<ItemSet id="1"><Slot name="Belt" itemId="9" active="true"/></ItemSet>
</Items></PathOfBuilding>"#;
    let mut state = state_with(xml)?;

    // Removing a ranged line clears mod_ranges while unchanged Variant lines keep variant*.
    state.update_item_text(
        "Belt",
        "Rarity: UNIQUE\nTest Belt\nLeather Belt\nVariant: Pre-nerf\nVariant: Current\n+35 to maximum Life",
    )?;
    let item = &doc(&state)?.items[0];
    assert_eq!(item.mod_ranges, [] as [pob_core::build_xml::ModRange; 0]);
    assert_eq!((item.variant, item.variant_alt), (Some(1), Some(2)));

    // Changing Variant lines clears variant and variant_alt*.
    state.update_item_text(
        "Belt",
        "Rarity: UNIQUE\nTest Belt\nLeather Belt\nVariant: Single\n+35 to maximum Life",
    )?;
    let item = &doc(&state)?.items[0];
    assert_eq!((item.variant, item.variant_alt), (None, None));

    state.undo()?;
    state.undo()?;
    let restored = &doc(&state)?.items[0];
    assert_eq!(restored.mod_ranges.len(), 2);
    assert_eq!((restored.variant, restored.variant_alt), (Some(1), Some(2)));
    Ok(())
}

#[test]
fn update_item_text_keeps_mod_ranges_when_only_selected_variant_changes() -> TestResult {
    let xml = r#"<PathOfBuilding><Build level="70" className="Witch"/>
<Items activeItemSet="1">
<Item id="4" variant="1">Rarity: UNIQUE
Test Ring
Iron Ring
Selected Variant: 2
+15 to Armour<ModRange id="1" range="0.4"/>
+35 to maximum Life<ModRange id="2" range="0.9"/></Item>
<ItemSet id="1"><Slot name="Ring 1" itemId="4" active="true"/></ItemSet>
</Items><Tree activeSpec="1"><Spec classId="3" nodes="1"/></Tree></PathOfBuilding>"#;
    let mut state = state_with(xml)?;

    // The variant line is not a mod line, so range IDs stay valid.
    state.update_item_text(
        "Ring 1",
        "Rarity: UNIQUE\nTest Ring\nIron Ring\nSelected Variant: 3\n+15 to Armour\n+35 to maximum Life",
    )?;
    assert_eq!(doc(&state)?.items[0].mod_ranges.len(), 2);

    // Inserting a mod line shifts the line indexes, so the ranges are cleared.
    state.update_item_text(
        "Ring 1",
        "Rarity: UNIQUE\nTest Ring\nIron Ring\nSelected Variant: 3\n+5 to Strength\n+15 to Armour\n+35 to maximum Life",
    )?;
    assert_eq!(doc(&state)?.items[0].mod_ranges.len(), 0);
    Ok(())
}

#[test]
fn remove_gem_keeps_main_active_skill_for_multi_effect_gems_and_unloaded_data() -> TestResult {
    let xml = r#"<PathOfBuilding2><Build level="10" className="Sorceress" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true" mainActiveSkill="3">
  <Gem nameSpec="Multi" skillId="SparkPlayer" enabled="true"/>
  <Gem nameSpec="Arc" skillId="ArcPlayer" enabled="true"/>
  <Gem nameSpec="Arcane Surge Support" skillId="ArcaneSurgePlayer" enabled="true"/>
</Skill></SkillSet></Skills></PathOfBuilding2>"#;

    // Game data is not loaded: the active skill count of every gem is unknown.
    let mut state = state_with(xml)?;
    state.remove_gem(0, 2)?;
    assert_eq!(doc(&state)?.skill_sets[0].groups[0].main_active_skill, 3);

    // The group has a gem with additional granted effects, so the index is kept.
    let mut state = state_with(xml)?;
    state.load_bundle(poe2_skill_bundle()?);
    state.remove_gem(0, 1)?;
    let group = &doc(&state)?.skill_sets[0].groups[0];
    assert_eq!((group.main_active_skill, group.gems.len()), (3, 2));
    Ok(())
}

#[test]
fn add_gem_resolves_same_name_active_and_support_gems_by_id() -> TestResult {
    let xml = r#"<PathOfBuilding2><Build level="10" className="Sorceress"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true"/></SkillSet></Skills></PathOfBuilding2>"#;
    let mut bundle = crate::tests::bundle(Game::Poe2)?;
    let gem =
        |id: &str, skill_id: &str, is_support: bool| gem_json(id, "Unleash", skill_id, is_support);
    bundle.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": Game::Poe2, "upstream_commit": "test", "bases": [],
        "gems": [gem("GemUnleash", "UnleashPlayer", false),
                 gem("GemSupportUnleash", "SupportUnleashPlayer", true)],
        "skills": [skill_json("UnleashPlayer", "Unleash", false),
                   skill_json("SupportUnleashPlayer", "Unleash", true)]
    })))?;
    let mut state = state_with(xml)?;
    state.load_bundle(bundle);
    let ids = |state: &crate::AppState| -> Result<Vec<_>, Box<dyn std::error::Error>> {
        Ok(doc(state)?.skill_sets[0].groups[0]
            .gems
            .iter()
            .map(|gem| (gem.gem_id.clone(), gem.skill_id.clone()))
            .collect())
    };
    let by = |gem_id, skill_id| GemPick {
        name: "Unleash",
        gem_id,
        skill_id,
    };

    state.add_gem(
        0,
        &by(Some("GemSupportUnleash"), Some("SupportUnleashPlayer")),
        Some(1),
        Some(0),
    )?;
    state.add_gem(0, &by(Some("GemUnleash"), None), Some(1), Some(0))?;
    state.add_gem(0, &by(None, Some("SupportUnleashPlayer")), Some(1), Some(0))?;
    state.add_gem(
        0,
        &by(Some("Stale"), Some("UnleashPlayer")),
        Some(1),
        Some(0),
    )?;
    state.add_gem(0, &GemPick::named("Unleash"), Some(1), Some(0))?;
    let pair = |gem: &str, skill: &str| (Some(gem.to_owned()), Some(skill.to_owned()));
    assert_eq!(
        ids(&state)?,
        [
            pair("GemSupportUnleash", "SupportUnleashPlayer"),
            pair("GemUnleash", "UnleashPlayer"),
            pair("GemSupportUnleash", "SupportUnleashPlayer"),
            pair("GemUnleash", "UnleashPlayer"),
            pair("GemUnleash", "UnleashPlayer"),
        ]
    );
    Ok(())
}
