use pob_core::build_xml::BuildDocument;
use pob_core::tree_annotations::{NodeGrantedSkill, ThresholdAttribute, ThresholdSocket};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use serde_json::json;

use super::node_tooltip::{node_granted_skills, unsupported_stat_lines};
use super::passive_tree_annotations;
use crate::calc::Poe2GameData;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Socket 10 at the origin. 966 is the medium radius (1150 times the distance multiplier 0.84).
fn tree() -> Result<PassiveTreeData, serde_json::Error> {
    let nodes = [
        (1, "class_start", -9000.0, ""),
        (10, "jewel_socket", 0.0, ""),
        (11, "normal", 500.0, "+30 to Intelligence"),
        (12, "normal", -500.0, "+5 to any Attribute"),
        (13, "normal", 900.0, "+5 to any Attribute"),
        (14, "normal", -900.0, "+50 to Dexterity"),
        (15, "normal", 1500.0, "+40 to Strength"),
    ];
    let groups: Vec<_> = nodes
        .iter()
        .map(|&(id, _, x, _)| json!({"id": id, "x": x, "y": 0.0, "orbits": [0], "nodes": [id]}))
        .collect();
    let nodes: Vec<_> = nodes
        .iter()
        .map(|&(id, kind, _, stat)| {
            let stats: Vec<&str> = [stat].into_iter().filter(|s| !s.is_empty()).collect();
            json!({"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
                   "id": id, "name": "Node", "kind": kind,
                   "stats": stats,
                   "in_edges": [], "out_edges": [], "grant_passive_points": 0,
                   "group_id": id, "orbit": 0, "orbit_index": 0})
        })
        .collect();
    serde_json::from_value(json!({
        "mastery_effects": {}, "game": "poe2", "tree_version": "0_5", "upstream_commit": "t",
        "attribute_options": pob_fixtures::poe2_attribute_options(),
        "groups": groups, "nodes": nodes, "classes": [{ "id": 7, "name": "Sorceress",
            "start_node": 1, "ascendancies": [], "base_str": 7, "base_dex": 7, "base_int": 15 }]
    }))
}

/// The threshold sockets of a build with the inner XML of its spec.
fn threshold_sockets(spec: &str) -> Result<Vec<ThresholdSocket>, Box<dyn std::error::Error>> {
    let xml = format!(
        "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"7\" {spec}</Spec></Tree>\
         <Items activeItemSet=\"1\"/><Skills/>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\"/></Config></PathOfBuilding2>"
    );
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(
        json!({"game": "poe2", "upstream_commit": "t", "gems": [], "bases": [], "skills": []}),
    ))?;
    let tree = tree()?;
    let parser = crate::mod_parser::ModParser::from_tree(
        &data,
        &tree,
        pob_fixtures::cached_poe2_constants(),
    );
    let doc = BuildDocument::parse(&xml)?;
    let game = Poe2GameData::new(&tree, &data, pob_fixtures::cached_poe2_constants(), &parser);
    Ok(passive_tree_annotations(&doc, game).threshold_sockets)
}

fn socket_10(attributes: &[ThresholdAttribute]) -> Vec<ThresholdSocket> {
    vec![ThresholdSocket {
        socket_id: 10,
        attributes: attributes.to_vec(),
    }]
}

#[test]
fn a_socket_counts_the_attributes_that_the_build_chose_for_the_nodes_in_its_radius() -> TestResult {
    use ThresholdAttribute::{Dexterity, Intelligence};
    // 30 Intelligence from node 11 and 50 Dexterity from node 14. An attribute node without a
    // choice gives nothing, and node 15 is outside the medium radius.
    assert_eq!(
        threshold_sockets("nodes=\"1,10\">")?,
        socket_10(&[Dexterity])
    );
    // The chosen nodes 12 and 13 add 5 each (`pobbin_B-iYfZBN_50L`, socket 32763).
    let chosen = "nodes=\"1,10,12,13\"><Overrides>\
                  <AttributeOverride strNodes=\"\" dexNodes=\"\" intNodes=\"12,13\"/></Overrides>";
    assert_eq!(
        threshold_sockets(chosen)?,
        socket_10(&[Dexterity, Intelligence])
    );
    Ok(())
}

#[test]
fn a_socket_leaves_out_the_nodes_of_weapon_sets() -> TestResult {
    // Upstream gives the modifiers of node 14 a `WeaponSet1` condition.
    assert_eq!(
        threshold_sockets("nodes=\"1,10,14\"><WeaponSet1 nodes=\"14\"/>")?,
        []
    );
    assert_eq!(
        threshold_sockets("nodes=\"1,10,14\">")?,
        socket_10(&[ThresholdAttribute::Dexterity])
    );
    Ok(())
}

/// Game data with the skills `(id, name)`, and a gem for each skill when `gems`.
fn skill_data(skills: &[(&str, &str)], gems: bool) -> Result<GameDataBundle, serde_json::Error> {
    let skill = |(id, name): &(&str, &str)| {
        json!({
            "quality_stats": [], "alt_quality_stats": [], "id": id,
            "name": name, "is_support": false, "cast_time": null,
            "base_effectiveness": null, "incremental_effectiveness": null,
            "damage_effectiveness": null, "skill_types": [], "require_skill_types": [],
            "add_skill_types": [], "exclude_skill_types": [], "levels": [],
            "stat_sets": [{"label": null, "base_flags": [], "stat_keys": [], "constant_stats": [],
                           "stat_map": {}, "levels": []}]
        })
    };
    let gem = |(id, name): &(&str, &str)| {
        json!({
            "id": format!("G/{id}"), "name": name,
            "granted_effect_id": id, "is_support": false, "natural_max_level": 20,
            "req_str": 0, "req_dex": 0, "req_int": 0, "additional_granted_effect_ids": [],
            "secondary_granted_effect_id": null, "tags": []
        })
    };
    let gems: Vec<_> = if gems {
        skills.iter().map(gem).collect()
    } else {
        Vec::new()
    };
    let skills: Vec<_> = skills.iter().map(skill).collect();
    serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test", "gems": gems, "skills": skills
    })))
}

#[test]
fn lines_that_do_not_parse_are_unsupported_unless_a_joined_line_parses() -> TestResult {
    let stats = [
        "+5 to any Attribute",
        "Gibberish that no modifier reads",
        "15% increased",
        "maximum Life",
    ]
    .map(str::to_owned);
    let data = skill_data(&[], false)?;
    let parser = crate::mod_parser::ModParser::new(
        &data,
        &pob_data_gen::tree::TreeNames::default(),
        pob_fixtures::cached_poe2_constants(),
    );
    assert_eq!(unsupported_stat_lines(&data, &stats, &parser), [1]);
    Ok(())
}

#[test]
fn a_node_names_the_skills_of_gems_that_it_grants() -> TestResult {
    let skills = [
        ("SorceryWardPlayer", "Sorcery Ward"),
        ("AlignFatePlayer", "Align Fate"),
    ];
    let stats = [
        "Grants Skill: Sorcery Ward",
        "Grants Skill: Align Fate",
        "Grants Skill: Kelari's Judgement",
    ]
    .map(str::to_owned);
    let granted = |id: &str| NodeGrantedSkill {
        skill_id: id.to_owned(),
        level: 1,
    };
    let data = skill_data(&skills, true)?;
    let parser = crate::mod_parser::ModParser::new(
        &data,
        &pob_data_gen::tree::TreeNames::default(),
        pob_fixtures::cached_poe2_constants(),
    );
    assert_eq!(
        node_granted_skills(&data, &stats, &parser),
        [granted("SorceryWardPlayer"), granted("AlignFatePlayer")]
    );
    // Upstream does not parse a line that grants a skill that no gem has.
    assert_eq!(unsupported_stat_lines(&data, &stats, &parser), [2]);
    // Upstream shows only the skills of gems.
    let no_gems = skill_data(&skills, false)?;
    let no_gems_parser = crate::mod_parser::ModParser::new(
        &no_gems,
        &pob_data_gen::tree::TreeNames::default(),
        pob_fixtures::cached_poe2_constants(),
    );
    assert_eq!(node_granted_skills(&no_gems, &stats, &no_gems_parser), []);
    assert_eq!(
        unsupported_stat_lines(&no_gems, &stats, &no_gems_parser),
        [0, 1, 2]
    );
    Ok(())
}
