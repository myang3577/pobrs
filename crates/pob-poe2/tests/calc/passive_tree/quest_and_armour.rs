//! Quest reward node scaling exclusions (`CalcSetup.lua:394, 401`) and `apply_to_armour` notable
//! counting (`PassiveSpec.lua:2018`, `CalcSetup.lua:1119-1163`).

use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::calculate_build;
use serde_json::json;

use crate::{NO_QUESTS, constants, data, num};

fn custom_tree(nodes: &serde_json::Value) -> Result<PassiveTreeData, String> {
    let raw = json!({
        "game": "poe2",
        "tree_version": "1_0",
        "upstream_commit": "test",
        "classes": [{
            "id": 6,
            "name": "Warrior",
            "base_str": 15,
            "base_dex": 7,
            "base_int": 7,
            "start_node": 1,
            "ascendancies": [{ "id": "Smith of Kitava", "name": "Smith of Kitava" }]
        }],
        "groups": [
            { "id": 1, "x": 0.0, "y": 0.0, "orbits": [0, 1], "nodes": [1, 2, 3, 4, 5, 6, 7, 8] }
        ],
        "nodes": nodes,
        "mastery_effects": {}
    });
    serde_json::from_value(raw).map_err(|err| err.to_string())
}

fn node(
    id: u32,
    name: &str,
    kind: &str,
    stats: &[&str],
    extra: &[(&str, serde_json::Value)],
) -> serde_json::Value {
    let mut obj = json!({
        "id": id,
        "name": name,
        "kind": kind,
        "ascendancy_name": null,
        "class_start_index": null,
        "group_id": 1,
        "orbit": 0,
        "orbit_index": 0,
        "out_edges": [],
        "in_edges": [],
        "stats": stats,
        "grant_passive_points": 0,
        "mastery_effect_ids": [],
        "unlock_nodes": [],
        "free_allocate": false
    });
    if let Some(map) = obj.as_object_mut() {
        for (key, value) in extra {
            map.insert((*key).to_owned(), value.clone());
        }
    }
    obj
}

fn run_custom(tree: &PassiveTreeData, nodes_csv: &str, items_xml: &str) -> Result<f64, String> {
    let xml = format!(
        "<PathOfBuilding2>\
         <Build level=\"1\" className=\"Warrior\" ascendClassName=\"Smith of Kitava\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"1_0\" classId=\"6\" ascendClassId=\"1\" nodes=\"{nodes_csv}\">\
         <Sockets><Socket nodeId=\"7\" itemId=\"1\"/></Sockets></Spec></Tree>\
         <Items activeItemSet=\"1\">{items_xml}<ItemSet id=\"1\"/></Items>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\">{NO_QUESTS}</ConfigSet></Config>\
         </PathOfBuilding2>"
    );
    let doc = BuildDocument::parse(&xml).map_err(|err| err.to_string())?;
    let out = calculate_build(&doc, tree, &data()?, &constants()?).output;
    Ok(num(&out, "Life"))
}

#[test]
fn hulking_form_and_radius_notable_scaling_skip_quest_reward_nodes() -> Result<(), String> {
    let tree = custom_tree(&json!([
        node(1, "Warrior", "class_start", &[], &[]),
        node(
            2,
            "Hulking Form",
            "notable",
            &["50% increased effect of Small Passive Skills"],
            &[("ascendancy_name", json!("Titan"))],
        ),
        node(3, "Ordinary Small", "normal", &["+20 to maximum Life"], &[]),
        node(
            4,
            "Candlemass' Essence",
            "normal",
            &["+20 to maximum Life"],
            &[
                ("free_allocate", json!(true)),
                ("quest_reward", json!(true))
            ],
        ),
        node(
            5,
            "Ordinary Notable",
            "notable",
            &["+20 to maximum Life"],
            &[]
        ),
        node(
            6,
            "Quest Notable",
            "notable",
            &["+20 to maximum Life"],
            &[
                ("free_allocate", json!(true)),
                ("quest_reward", json!(true))
            ],
        ),
        node(7, "Jewel Socket", "jewel_socket", &[], &[]),
    ]))?;

    let base = run_custom(&tree, "1", "")?;
    // Hulking Form (+50%) scales ordinary small node (+20 -> +30) but skips quest node (+20).
    let with_small = run_custom(&tree, "1,2,3", "")?;
    let with_quest_small = run_custom(&tree, "1,2,4", "")?;
    assert_eq!(with_small - base, 30.0);
    assert_eq!(with_quest_small - base, 20.0);

    // Radius jewel (+50% notable effect) scales ordinary notable (+20 -> +30)
    // but skips quest notable (+20).
    let jewel = "<Item id=\"1\">Rarity: RARE\nTest Jewel\nTime-Lost Sapphire\n\
                 Radius: Large\n50% increased Effect of Notable Passive Skills in Radius</Item>";
    let with_notable = run_custom(&tree, "1,5,7", jewel)?;
    let with_quest_notable = run_custom(&tree, "1,6,7", jewel)?;
    assert_eq!(with_notable - base, 30.0);
    assert_eq!(with_quest_notable - base, 20.0);
    Ok(())
}

#[test]
fn smith_of_kitava_counts_notables_by_apply_to_armour_flag() -> Result<(), String> {
    let tree = custom_tree(&json!([
        node(1, "Warrior", "class_start", &[], &[]),
        node(
            2,
            "Smith Counter",
            "notable",
            &["+10 to maximum Life for each connected notable passive skill allocated"],
            &[],
        ),
        // Flagged `apply_to_armour` without "Body Armour grants" text (for example Master at Arms).
        node(
            3,
            "Weapon Mastery: Malice",
            "notable",
            &["+5% to Critical Hit Chance"],
            &[("apply_to_armour", json!(true))],
        ),
        // Flagged Smith notable.
        node(
            4,
            "Leather Bindings",
            "notable",
            &["Body Armour grants Regenerate 5% of Life per second"],
            &[("apply_to_armour", json!(true))],
        ),
        // Unflagged notable with "Body Armour grants" text must NOT count.
        node(
            5,
            "Unflagged Notable",
            "notable",
            &["Body Armour grants +10 to Armour"],
            &[],
        ),
    ]))?;

    let base = run_custom(&tree, "1,2", "")?;
    let with_two_flagged = run_custom(&tree, "1,2,3,4", "")?;
    let with_unflagged = run_custom(&tree, "1,2,5", "")?;
    assert_eq!(with_two_flagged - base, 20.0);
    assert_eq!(with_unflagged - base, 0.0);
    Ok(())
}
