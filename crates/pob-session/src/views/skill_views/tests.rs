//! Tests for backend-computed `SkillGroupView.active_skills`, `SkillGroupView.display_label`, and
//! `GemView.is_support`.

use std::sync::Arc;

use pob_build::{FixedWeaponSets, GroupWeaponSets, SkillGroupUpdate};
use pob_core::Game;
use pob_core::build_xml::{BuildDocument, SkillWeaponSets};
use pob_data_gen::game_data::GameDataBundle;
use serde_json::json;

use crate::tests::{test_data_internal, test_state};
use crate::views::skill_views::GemFields;
use crate::views::{BuildView, ItemViewCache, SessionView, build_view};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn skill_entry(id: &str, name: &str, is_support: bool) -> serde_json::Value {
    json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": id, "name": name, "is_support": is_support, "cast_time": 0.7,
        "base_effectiveness": null, "incremental_effectiveness": null,
        "damage_effectiveness": null, "skill_types": [], "require_skill_types": [],
        "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{"stat_interpolation": [], "level": 1, "level_requirement": 1, "cost": {}, "reservation": {}}],
        "stat_sets": [{
            "label": null, "base_flags": [], "stat_keys": [], "constant_stats": [],
            "stat_map": {}, "levels": []
        }]
    })
}

fn gem_entry(
    id: &str,
    name: &str,
    granted: &str,
    secondary: Option<&str>,
    is_support: bool,
) -> serde_json::Value {
    json!({
        "id": id, "name": name, "granted_effect_id": granted,
        "secondary_granted_effect_id": secondary, "additional_granted_effect_ids": [], "granted_effect_display_order": [], "listing": "listed",
        "is_support": is_support, "natural_max_level": 20,
        "req_str": 0, "req_dex": 0, "req_int": 100, "tags": []
    })
}

fn poe1_data(
    gems: &serde_json::Value,
    skills: &serde_json::Value,
) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    Ok(serde_json::from_value(pob_fixtures::complete_game_data(
        json!({
            "game": "poe1",
            "upstream_commit": "test",
            "bases": [],
            "gems": gems,
            "skills": skills
        }),
    ))?)
}

fn poe1_vaal_data() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    poe1_data(
        &json!([
            gem_entry(
                "Gems/VaalFireball",
                "Vaal Fireball",
                "VaalFireball",
                Some("Fireball"),
                false
            ),
            gem_entry("Gems/Arc", "Arc", "Arc", None, false),
            gem_entry(
                "Gems/AddedFire",
                "Added Fire Damage Support",
                "SupportAddedFire",
                None,
                true
            )
        ]),
        &json!([
            skill_entry("VaalFireball", "Vaal Fireball", false),
            skill_entry("Fireball", "Fireball", false),
            skill_entry("Arc", "Arc", false),
            skill_entry("SupportAddedFire", "Added Fire Damage", true)
        ]),
    )
}

fn view_for_xml(xml: &str, data: &GameDataBundle) -> Result<BuildView, Box<dyn std::error::Error>> {
    let doc = BuildDocument::parse(xml)?;
    let mut game_data = test_data_internal(doc.game)?;
    game_data.data = data.clone();
    Ok(build_view(
        &doc,
        None,
        Some(&Arc::new(game_data)),
        None,
        None,
        SessionView::default(),
        &mut ItemViewCache::default(),
    )?)
}

#[test]
fn vaal_gem_yields_two_active_skills_and_selects_index_two() -> TestResult {
    let mut game_data = test_data_internal(Game::Poe1)?;
    game_data.data = poe1_vaal_data()?;
    let xml = "<PathOfBuilding><Build level=\"30\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree>\
        <Skills activeSkillSet=\"1\"><SkillSet id=\"1\">\
        <Skill enabled=\"true\" mainActiveSkill=\"1\">\
        <Gem nameSpec=\"Vaal Fireball\" gemId=\"Gems/VaalFireball\" skillId=\"VaalFireball\" enabled=\"true\"/>\
        <Gem nameSpec=\"Arc\" gemId=\"Gems/Arc\" skillId=\"Arc\" enabled=\"true\"/>\
        <Gem nameSpec=\"Added Fire Damage Support\" gemId=\"Gems/AddedFire\" skillId=\"SupportAddedFire\" enabled=\"true\"/>\
        </Skill></SkillSet></Skills></PathOfBuilding>";
    let state = test_state();
    state.import_build(xml)?;
    state.lock()?.load_game_data(game_data);

    let initial = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(
        initial.skills[0].active_skills,
        vec!["Vaal Fireball", "Fireball", "Arc"]
    );
    assert_eq!(
        initial.skills[0].display_label, "Vaal Fireball, Arc",
        "the label names a Vaal gem once, by its Vaal skill, and omits supports"
    );
    assert!(!initial.skills[0].gems[0].is_support);
    assert!(initial.skills[0].gems[2].is_support);

    let selected = state.update_skill_group(
        0,
        SkillGroupUpdate {
            main_active_skill: Some(2),
            ..SkillGroupUpdate::default()
        },
    )?;
    assert_eq!(selected.skills[0].main_active_skill, 2);
    assert_eq!(
        selected.skills[0].active_skills[1], "Fireball",
        "index 2 picks the secondary Fireball active skill from the single Vaal gem"
    );
    Ok(())
}

#[test]
fn single_vaal_gem_exposes_both_active_skills_for_selection() -> TestResult {
    let data = poe1_vaal_data()?;
    let view = view_for_xml(
        "<PathOfBuilding><Build level=\"1\" className=\"Marauder\"/>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\" mainActiveSkill=\"2\">\
         <Gem nameSpec=\"Vaal Fireball\" gemId=\"Gems/VaalFireball\" skillId=\"VaalFireball\" enabled=\"true\"/>\
         </Skill></SkillSet></Skills></PathOfBuilding>",
        &data,
    )?;
    assert_eq!(
        view.skills[0].active_skills,
        vec!["Vaal Fireball", "Fireball"]
    );
    assert_eq!(view.skills[0].main_active_skill, 2);
    Ok(())
}

#[test]
fn display_label_is_the_user_label_or_no_active_skills_for_supports_only() -> TestResult {
    let data = poe1_vaal_data()?;
    let view = view_for_xml(
        "<PathOfBuilding><Build level=\"1\" className=\"Marauder\"/>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\">\
         <Skill enabled=\"true\" label=\" \">\
         <Gem nameSpec=\"Added Fire Damage Support\" gemId=\"Gems/AddedFire\" skillId=\"SupportAddedFire\" enabled=\"true\"/>\
         <Gem nameSpec=\"Arc\" gemId=\"Gems/Arc\" skillId=\"Arc\" enabled=\"false\"/>\
         </Skill>\
         <Skill enabled=\"true\" label=\"Clear\">\
         <Gem nameSpec=\"Arc\" gemId=\"Gems/Arc\" skillId=\"Arc\" enabled=\"true\"/>\
         </Skill></SkillSet></Skills></PathOfBuilding>",
        &data,
    )?;
    let labels: Vec<&str> = view
        .skills
        .iter()
        .map(|group| group.display_label.as_str())
        .collect();
    assert_eq!(labels, vec!["<No active skills>", "Clear"]);
    Ok(())
}

#[test]
fn poe2_resolves_active_skills_and_marks_unsuffixed_supports() -> TestResult {
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2",
        "upstream_commit": "test",
        "bases": [],
        "gems": [
            gem_entry("Gems/BallLightning", "Ball Lightning", "BallLightning", None, false),
            gem_entry("Gems/ChainI", "Chain I", "SupportChain", None, true)
        ],
        "skills": [
            skill_entry("BallLightning", "Ball Lightning", false),
            skill_entry("SupportChain", "Chain I", true)
        ]
    })))?;
    let view = view_for_xml(
        "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\"/>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\">\
         <Gem nameSpec=\"Ball Lightning\" gemId=\"Gems/BallLightning\" skillId=\"BallLightning\" enabled=\"true\"/>\
         <Gem nameSpec=\"Chain I\" gemId=\"Gems/ChainI\" skillId=\"SupportChain\" enabled=\"true\"/>\
         </Skill></SkillSet></Skills></PathOfBuilding2>",
        &data,
    )?;
    assert_eq!(view.skills[0].active_skills, vec!["Ball Lightning"]);
    assert_eq!(view.skills[0].display_label, "Ball Lightning");
    assert!(!view.skills[0].gems[0].is_support);
    assert!(view.skills[0].gems[1].is_support);
    Ok(())
}

#[test]
fn a_poe2_support_has_only_the_numbers_that_the_game_gives_it() -> TestResult {
    let mut leveled = skill_entry("SupportLeveled", "Leveled", true);
    leveled["levels"] = json!(
        [1, 2].map(|level| json!({"stat_interpolation": [], "level": level,
        "level_requirement": 1, "cost": {}, "reservation": {}}))
    );
    leveled["quality_stats"] =
        json!([{"stat": "damage_+%", "per_quality": 1.0, "stat_set_indexes": []}]);
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test", "bases": [],
        "gems": [
            gem_entry("Gems/Arc", "Arc", "Arc", None, false),
            gem_entry("Gems/ChainI", "Chain I", "SupportChain", None, true),
            gem_entry("Gems/Leveled", "Leveled", "SupportLeveled", None, true)
        ],
        "skills": [
            skill_entry("Arc", "Arc", false),
            skill_entry("SupportChain", "Chain I", true),
            leveled
        ]
    })))?;
    let view = view_for_xml(
        "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\"/>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\">\
         <Gem nameSpec=\"Arc\" enabled=\"true\"/><Gem nameSpec=\"Chain I\" enabled=\"true\"/>\
         <Gem nameSpec=\"Leveled\" enabled=\"true\"/><Gem nameSpec=\"Unknown\" enabled=\"true\"/>\
         </Skill></SkillSet></Skills></PathOfBuilding2>",
        &data,
    )?;
    let fields: Vec<GemFields> = view.skills[0].gems.iter().map(|gem| gem.fields).collect();
    let none = GemFields {
        level: false,
        quality: false,
    };
    assert_eq!(
        fields,
        [GemFields::ALL, none, GemFields::ALL, GemFields::ALL]
    );
    Ok(())
}

#[test]
fn vaal_global_effect_respects_enable_global1_false_and_skips_disabled_gems() -> TestResult {
    let mut vaal_grace = skill_entry("VaalGrace", "Vaal Grace", false);
    vaal_grace["base_mods"] = json!([{
        "name": "EvadeChance",
        "mod_type": "BASE",
        "value": 15,
        "flags": 0,
        "keyword_flags": 0,
        "tags": [{"type": "GlobalEffect", "effectType": "Aura"}]
    }]);
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1",
        "upstream_commit": "test",
        "bases": [],
        "gems": [
            gem_entry("Gems/VaalGrace", "Vaal Grace", "VaalGrace", Some("Grace"), false),
            gem_entry("Gems/Arc", "Arc", "Arc", None, false)
        ],
        "skills": [
            vaal_grace,
            skill_entry("Grace", "Grace", false),
            skill_entry("Arc", "Arc", false)
        ]
    })))?;
    let view = view_for_xml(
        "<PathOfBuilding><Build level=\"1\" className=\"Marauder\"/>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\">\
         <Gem nameSpec=\"Vaal Grace\" gemId=\"Gems/VaalGrace\" skillId=\"VaalGrace\" \
              enabled=\"true\" enableGlobal1=\"false\" enableGlobal2=\"true\"/>\
         <Gem nameSpec=\"Arc\" gemId=\"Gems/Arc\" skillId=\"Arc\" enabled=\"false\"/>\
         </Skill></SkillSet></Skills></PathOfBuilding>",
        &data,
    )?;
    assert_eq!(
        view.skills[0].active_skills,
        vec!["Grace"],
        "enableGlobal1=false hides Vaal Grace and enabled=false hides Arc"
    );
    Ok(())
}

#[test]
fn unloaded_data_falls_back_to_enabled_non_support_gem_names() -> TestResult {
    let doc = BuildDocument::parse(
        "<PathOfBuilding><Build level=\"1\" className=\"Marauder\"/>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\">\
         <Gem nameSpec=\"Cleave\" enabled=\"true\"/>\
         <Gem nameSpec=\"Disabled Skill\" enabled=\"false\"/>\
         <Gem nameSpec=\"Brutality Support\" enabled=\"true\"/>\
         </Skill></SkillSet></Skills></PathOfBuilding>",
    )?;
    let view = build_view(
        &doc,
        None,
        None,
        None,
        None,
        SessionView::default(),
        &mut ItemViewCache::default(),
    )?;
    assert_eq!(view.skills[0].active_skills, vec!["Cleave"]);
    assert_eq!(view.skills[0].display_label, "Cleave");
    assert!(view.skills[0].gems[2].is_support);
    assert_eq!(view.skills[0].spirit_reserved_flat, None);
    assert_eq!(view.skills[0].spirit_reserved_percent, None);
    assert_eq!(view.skills[0].spirit_reservation_active, None);
    Ok(())
}

#[test]
fn skill_views_align_poe2_group_spirit_reservations_and_omit_for_poe1_or_unevaluated() -> TestResult
{
    let doc = BuildDocument::parse(
        "<PathOfBuilding2><Build level=\"20\" className=\"Witch\"/>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\">\
         <Skill enabled=\"true\" label=\"Aura\"/>\
         <Skill enabled=\"false\" label=\"Off\"/>\
         </SkillSet></Skills></PathOfBuilding2>",
    )?;

    let unevaluated = build_view(
        &doc,
        None,
        None,
        None,
        None,
        SessionView::default(),
        &mut ItemViewCache::default(),
    )?;
    assert_eq!(unevaluated.skills[0].spirit_reserved_flat, None);
    assert_eq!(unevaluated.skills[0].spirit_reservation_active, None);

    let output = pob_build::UnifiedCalcOutput {
        group_spirit_reservations: Some(vec![
            pob_build::GroupSpiritReservation {
                group_index: 0,
                flat: 30.0,
                percent: 15.0,
                active: true,
            },
            pob_build::GroupSpiritReservation {
                group_index: 1,
                flat: 0.0,
                percent: 0.0,
                active: false,
            },
        ]),
        ..pob_build::UnifiedCalcOutput::empty(Game::Poe2)
    };
    let evaluated = build_view(
        &doc,
        None,
        None,
        Some(output),
        None,
        SessionView::default(),
        &mut ItemViewCache::default(),
    )?;
    assert_eq!(evaluated.skills[0].spirit_reserved_flat, Some(30.0));
    assert_eq!(evaluated.skills[0].spirit_reserved_percent, Some(15.0));
    assert_eq!(evaluated.skills[0].spirit_reservation_active, Some(true));
    assert_eq!(evaluated.skills[1].spirit_reserved_flat, Some(0.0));
    assert_eq!(evaluated.skills[1].spirit_reservation_active, Some(false));
    Ok(())
}

fn empty_game_data(game: &str) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    Ok(serde_json::from_value(pob_fixtures::complete_game_data(
        json!({
            "game": game,
            "upstream_commit": "test",
            "bases": [],
            "gems": [],
            "skills": []
        }),
    ))?)
}

#[test]
fn gem_skill_id_resolves_from_loaded_game_data_only() -> TestResult {
    let xml = "<PathOfBuilding><Build level=\"1\" className=\"Marauder\"/>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\">\
         <Gem nameSpec=\"Arc\" enabled=\"true\"/>\
         <Gem nameSpec=\"Added Fire Damage Support\" gemId=\"Gems/AddedFire\" enabled=\"true\"/>\
         <Gem nameSpec=\"Unknown Gem\" enabled=\"true\"/>\
         </Skill></SkillSet></Skills></PathOfBuilding>";
    let loaded = view_for_xml(xml, &poe1_vaal_data()?)?;
    let ids: Vec<Option<&str>> = loaded.skills[0]
        .gems
        .iter()
        .map(|gem| gem.skill_id.as_deref())
        .collect();
    assert_eq!(ids, vec![Some("Arc"), Some("SupportAddedFire"), None]);

    let unloaded = build_view(
        &BuildDocument::parse(xml)?,
        None,
        None,
        None,
        None,
        SessionView::default(),
        &mut ItemViewCache::default(),
    )?;
    let gems = &unloaded.skills[0].gems;
    assert!(gems.iter().all(|gem| gem.skill_id.is_none()));
    Ok(())
}

#[test]
fn poe2_groups_show_the_weapon_sets_that_the_calculation_uses() -> TestResult {
    let xml = |root: &str| {
        format!(
            "<{root}><Build level=\"1\" className=\"Marauder\"/><Skills><SkillSet id=\"1\">\
             <Skill enabled=\"true\" set1=\"false\" set2=\"true\"/>\
             <Skill enabled=\"true\" source=\"Item:1:Bow\" slot=\"Weapon 1\" set1=\"false\" set2=\"true\"/>\
             </SkillSet></Skills></{root}>"
        )
    };
    let poe2 = view_for_xml(&xml("PathOfBuilding2"), &empty_game_data("poe2")?)?;
    let sets: Vec<_> = poe2.skills.iter().map(|group| group.weapon_sets).collect();
    assert_eq!(
        sets,
        [
            Some(GroupWeaponSets {
                sets: SkillWeaponSets::only(2),
                count: 2,
                valid: [true, true, true],
                fixed: None,
            }),
            Some(GroupWeaponSets {
                sets: SkillWeaponSets::only(1),
                count: 2,
                valid: [true, false, false],
                fixed: Some(FixedWeaponSets::Item),
            }),
        ]
    );
    let poe1 = view_for_xml(&xml("PathOfBuilding"), &empty_game_data("poe1")?)?;
    assert!(poe1.skills.iter().all(|group| group.weapon_sets.is_none()));
    Ok(())
}

fn label_data() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    poe1_data(
        &json!([
            gem_entry("Gems/Archmage", "Archmage", "Archmage", None, false),
            gem_entry("Gems/Spark", "Spark", "Spark", None, false),
            gem_entry(
                "Gems/Blasphemy",
                "Blasphemy Support",
                "SupportBlasphemy",
                None,
                true
            )
        ]),
        &json!([
            skill_entry("Archmage", "Archmage", false),
            skill_entry("Spark", "Spark", false),
            skill_entry("SupportBlasphemy", "Blasphemy", true)
        ]),
    )
}

#[test]
fn skill_groups_compute_upstream_display_label_and_view_state_tracks_skill_select_collapse()
-> TestResult {
    let xml = "<PathOfBuilding><Build level=\"1\" className=\"Marauder\"/>\
        <Calcs><Section id=\"SkillSelect\" subsection=\"ViewSkillDetails\" collapsed=\"true\"/></Calcs>\
        <Skills><SkillSet id=\"1\">\
        <Skill enabled=\"true\" label=\"Bossing\"><Gem enabled=\"true\" nameSpec=\"Cleave\"/></Skill>\
        <Skill enabled=\"true\">\
            <Gem enabled=\"true\" nameSpec=\"Spark\"/>\
            <Gem enabled=\"true\" nameSpec=\"Archmage\"/>\
            <Gem enabled=\"true\" nameSpec=\"Blasphemy Support\"/>\
        </Skill>\
        <Skill enabled=\"true\"><Gem enabled=\"true\" nameSpec=\"UnknownSkill\"/></Skill>\
        <Skill enabled=\"true\"/>\
        </SkillSet></Skills></PathOfBuilding>";
    let view = view_for_xml(xml, &label_data()?)?;
    let labels: Vec<&str> = view
        .skills
        .iter()
        .map(|group| group.display_label.as_str())
        .collect();
    assert_eq!(
        labels,
        vec![
            "Bossing",
            "Spark, Archmage",
            "<No active skills>",
            "<No active skills>"
        ]
    );
    assert!(view.view_state.calcs.skill_select_collapsed);
    Ok(())
}
