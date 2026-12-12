use pob_core::tree_annotations::{NodeGrantedSkill, ThresholdAttribute};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use serde_json::json;

use super::node_tooltip::{node_granted_skills, threshold_attributes, unsupported_stat_lines};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Socket 10 at the origin. 1380 is the medium radius (1150 times the distance multiplier).
fn tree() -> Result<PassiveTreeData, serde_json::Error> {
    let nodes = [
        (10, "jewel_socket", 0.0, "+5 to any Attribute"),
        (11, "normal", 500.0, "+25 to Intelligence"),
        (12, "normal", -1300.0, "+15 to Intelligence"),
        (13, "normal", 1500.0, "+40 to Strength"),
    ];
    let groups: Vec<_> = nodes
        .iter()
        .map(|&(id, _, x, _)| json!({"id": id, "x": x, "y": 0.0, "orbits": [0], "nodes": [id]}))
        .collect();
    let nodes: Vec<_> = nodes
        .iter()
        .map(|&(id, kind, _, stat)| {
            json!({"mastery_effect_ids": [], "id": id, "name": "Node", "kind": kind,
                   "stats": [stat], "in_edges": [], "out_edges": [], "grant_passive_points": 0,
                   "group_id": id, "orbit": 0, "orbit_index": 0})
        })
        .collect();
    serde_json::from_value(json!({
        "mastery_effects": {}, "game": "poe2", "tree_version": "0_5", "upstream_commit": "t",
        "groups": groups, "nodes": nodes, "classes": []
    }))
}

#[test]
fn a_socket_supports_the_threshold_jewels_of_40_attributes_in_its_medium_radius() -> TestResult {
    let supported = threshold_attributes(&tree()?);
    assert_eq!(
        supported.into_iter().collect::<Vec<_>>(),
        [(10, vec![ThresholdAttribute::Intelligence])]
    );
    Ok(())
}

#[test]
fn lines_that_do_not_parse_are_unsupported_unless_a_joined_line_parses() {
    let stats = [
        "+5 to any Attribute",
        "Gibberish that no modifier reads",
        "15% increased",
        "maximum Life",
    ]
    .map(str::to_owned);
    assert_eq!(unsupported_stat_lines(&stats), [1]);
}

#[test]
fn a_node_names_the_skills_of_gems_that_it_grants() -> TestResult {
    let skill = json!({
        "quality_stats": [], "alt_quality_stats": [], "id": "SorceryWardPlayer",
        "name": "Sorcery Ward", "is_support": false, "cast_time": null,
        "base_effectiveness": null, "incremental_effectiveness": null,
        "damage_effectiveness": null, "skill_types": [], "require_skill_types": [],
        "add_skill_types": [], "exclude_skill_types": [], "levels": [],
        "stat_sets": [{"label": null, "base_flags": [], "stat_keys": [], "constant_stats": [],
                       "stat_map": {}, "levels": []}]
    });
    let data = |gems| -> Result<GameDataBundle, serde_json::Error> {
        serde_json::from_value(pob_fixtures::complete_game_data(json!({
            "game": "poe2", "upstream_commit": "test", "gems": gems, "skills": [skill]
        })))
    };
    let gem = json!({
        "id": "G/SorceryWardPlayer", "name": "Sorcery Ward",
        "granted_effect_id": "SorceryWardPlayer", "is_support": false, "natural_max_level": 20,
        "req_str": 0, "req_dex": 0, "req_int": 0, "additional_granted_effect_ids": [],
        "secondary_granted_effect_id": null, "tags": []
    });
    let stats = ["Grants Skill: Sorcery Ward".to_owned()];
    let expected = NodeGrantedSkill {
        skill_id: "SorceryWardPlayer".to_owned(),
        level: 1,
    };
    assert_eq!(
        node_granted_skills(&data(json!([gem]))?, &stats),
        [expected]
    );
    // Upstream shows only the skills of gems.
    assert_eq!(node_granted_skills(&data(json!([]))?, &stats), []);
    Ok(())
}
