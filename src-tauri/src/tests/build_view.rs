use std::collections::BTreeMap;

use pob_app::{FixedWeaponSets, FullDpsSkillRow, GroupWeaponSets};
use pob_core::Game;
use pob_core::build_xml::SkillWeaponSets;
use pob_workbench::BuildView;
use pob_workbench::views::NonFiniteKind;
use serde_json::json;

use super::{DesktopFixture, workbench};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn view(xml: &str) -> Result<BuildView, Box<dyn std::error::Error>> {
    let fixture = DesktopFixture::new("build_view_wire")?;
    let state = workbench(&fixture);
    state.import_build(xml)?;
    state
        .build_view()?
        .ok_or_else(|| "missing build view".into())
}

#[test]
fn stats_serialize_as_numbers_and_non_finite_tags() -> TestResult {
    let mut view = view(r#"<PathOfBuilding><Build className="Marauder"/></PathOfBuilding>"#)?;
    view.stats = BTreeMap::from([("Life".to_owned(), 100.0)]);
    view.non_finite_stats = BTreeMap::from([
        ("ChaosDotEHP".to_owned(), NonFiniteKind::Inf),
        ("Down".to_owned(), NonFiniteKind::NegInf),
        ("SelfStunChance".to_owned(), NonFiniteKind::Nan),
    ]);
    let json = serde_json::to_value(&view)?;
    assert_eq!(json["stats"], json!({"Life": 100.0}));
    assert_eq!(
        json["non_finite_stats"],
        json!({"ChaosDotEHP": "inf", "Down": "-inf", "SelfStunChance": "nan"})
    );
    Ok(())
}

#[test]
fn passive_tree_fields_serialize_with_the_expected_shape() -> TestResult {
    let mut view = view(
        r#"<PathOfBuilding2><Build className="Witch"/>
        <Tree activeSpec="1"><Spec classId="1" nodes="1,2,3,4,5">
        <WeaponSet1 nodes="2,3"/><WeaponSet2 nodes="4"/><WeaponSet3 nodes="5"/>
        </Spec></Tree></PathOfBuilding2>"#,
    )?;
    view.node_notes.insert(2, "Take at level 10".to_owned());
    let json = serde_json::to_value(&view)?;
    assert_eq!(json.get("tree_version"), Some(&serde_json::Value::Null));
    assert_eq!(json["weapon_set_nodes"], json!([[2, 3], [4], [5]]));
    assert_eq!(json["node_notes"], json!({"2": "Take at level 10"}));
    assert_eq!(
        json["tree_annotations"],
        json!({"anointed_nodes": [], "timeless_nodes": [], "jewel_radii": [], "class_start_paths": [], "threshold_sockets": []})
    );
    Ok(())
}

#[test]
fn item_pool_fields_serialize_with_slots_and_set_references() -> TestResult {
    let view = view(
        r#"<PathOfBuilding><Build className="Marauder"/>
        <Tree activeSpec="1"><Spec classId="1"/>
        <Spec classId="1"><Sockets><Socket nodeId="9" itemId="3"/></Sockets></Spec>
        <Spec classId="1"><Sockets><Socket nodeId="9" itemId="3"/></Sockets></Spec></Tree>
        <Items activeItemSet="1">
        <Item id="1">Rarity: RARE
Doom Bite
Steel Ring</Item>
        <Item id="2">Rarity: RARE
Brood Eye
Cobalt Jewel</Item>
        <Item id="3">Rarity: RARE
Ember Shard
Crimson Jewel</Item>
        <ItemSet id="1"><Slot name="Ring 1" itemId="1"/></ItemSet>
        <ItemSet id="2"><Slot name="Ring 2" itemId="1"/></ItemSet>
        </Items></PathOfBuilding>"#,
    )?;
    let json = serde_json::to_value(&view)?;
    let items = &json["all_items"];
    assert_eq!(items[0]["equipped_slot"], "Ring 1");
    assert_eq!(items[0]["used_in_sets"], json!([1, 2]));
    assert_eq!(
        items[1].get("equipped_slot"),
        Some(&serde_json::Value::Null)
    );
    assert_eq!(items[1]["used_in_sets"], json!([]));
    assert_eq!(items[1]["used_in_specs"], json!([]));
    assert_eq!(items[1]["is_jewel"], true);
    assert_eq!(items[2]["used_in_specs"], json!([2, 3]));
    Ok(())
}

#[test]
fn skill_group_fields_serialize_with_counts_and_socket_matches() -> TestResult {
    let fixture = DesktopFixture::new("skill_group_wire")?;
    let state = workbench(&fixture);
    let data = fixture.write_game_data(Game::Poe1, "data")?;
    state.load_game_data(Game::Poe1, &data)?;
    state.import_build(
        r#"<PathOfBuilding><Build className="Marauder"/>
        <Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
        <Skills activeSkillSet="1"><SkillSet id="1">
        <Skill enabled="true" mainActiveSkill="1" slot="Weapon 1">
        <Gem nameSpec="Cleave" enabled="true" count="2"/>
        <Gem nameSpec="Fireball" enabled="true"/>
        </Skill></SkillSet></Skills></PathOfBuilding>"#,
    )?;
    let view = state.build_view()?.ok_or("missing build view")?;
    let group = serde_json::to_value(&view.skills[0])?;
    assert_eq!(group.get("group_count"), Some(&serde_json::Value::Null));
    assert_eq!(group["main_active_skill"], 1);
    assert_eq!(group["gems"][0]["count"], 2);
    assert_eq!(
        group["gems"][0]["err_msg"],
        "Unrecognised gem name 'Cleave'"
    );
    assert_eq!(group.get("item_sockets"), Some(&serde_json::Value::Null));
    assert_eq!(group["socket_matches"], json!([false, false]));
    assert!(group.get("is_persistent_buff").is_none());
    assert!(group["gems"][0].get("skill_id").is_none());
    assert!(group["gems"][0].get("color").is_none());
    Ok(())
}

#[test]
fn skill_choices_and_full_dps_serialize_in_the_build_view() -> TestResult {
    let mut view = view(
        r#"<PathOfBuilding2><Build className="Witch"/>
        <Skills><SkillSet id="1"><Skill enabled="true"/>
        <Skill enabled="true" slot="Weapon 1"/></SkillSet></Skills></PathOfBuilding2>"#,
    )?;
    view.skills[0].weapon_sets = Some(GroupWeaponSets {
        sets: SkillWeaponSets::only(2),
        count: 2,
        valid: [true, true, true],
        fixed: None,
    });
    view.skills[1].weapon_sets = Some(GroupWeaponSets {
        sets: SkillWeaponSets::only(1),
        count: 2,
        valid: [true, false, false],
        fixed: Some(FixedWeaponSets::Item),
    });
    view.skills[1].active_skill_gems = vec![0];
    view.full_dps_skills = vec![
        FullDpsSkillRow::new(0, "Firebolt", "Firebolt", 1.0),
        FullDpsSkillRow::new(1, "Blaze", "Blaze", 1.0),
    ];
    let json = serde_json::to_value(&view)?;
    assert_eq!(
        json["skills"][0]["weapon_sets"],
        json!({
            "sets": {"set1": false, "set2": true, "set3": false},
            "count": 2, "valid": [true, true, true], "fixed": null
        })
    );
    assert_eq!(
        json["skills"][1]["weapon_sets"],
        json!({
            "sets": {"set1": true, "set2": false, "set3": false},
            "count": 2, "valid": [true, false, false], "fixed": "item"
        })
    );
    assert_eq!(json["skills"][1]["active_skill_gems"], json!([0]));
    assert_eq!(json["full_dps_skills"][1]["skill_name"], "Blaze");
    Ok(())
}
