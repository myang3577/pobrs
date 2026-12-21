//! The `PoE` 2 attribute options and multiple-choice variants.

use pob_data_gen::tree::{AttributeOption, NodeVariant, PassiveTreeData, VariantRequirement};
use serde_json::{Value, json};

fn node(id: u32, extra: &Value) -> Value {
    let mut node = json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": id,
        "name": format!("N{id}"), "kind": "notable", "ascendancy_name": null,
        "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
        "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0
    });
    if let (Some(node), Some(extra)) = (node.as_object_mut(), extra.as_object()) {
        node.extend(extra.clone());
    }
    node
}

/// Node 1 is a variant node with two choices, node 2 needs the second one, and node 3 is a
/// preview of node 1.
fn tree_json(requirement: &Value) -> Value {
    json!({
        "mastery_effects": {}, "game": "poe2", "tree_version": "1_0", "upstream_commit": "x",
        "classes": [], "groups": [],
        "nodes": [
            node(1, &json!({"variants": [
                {"effect_id": 11, "name": "Redblade", "stats": ["Grants Skill: Forge"]},
                {"effect_id": 12, "name": "Mutewind", "stats": [], "icon": "Art/Mutewind.png"}
            ]})),
            node(2, &json!({"variant_requirement": requirement})),
            node(3, &json!({"variant_requirement": {"node_id": 1, "effect_id": null}})),
        ],
        "attribute_options": [
            {"name": "Strength", "stats": ["+5 to Strength"], "unlocked_by": []},
            {"name": "Damage", "stats": ["5% increased Damage"], "unlocked_by": [46454],
             "icon": "Art/Damage.png"}
        ]
    })
}

fn load(json: Value) -> Result<PassiveTreeData, String> {
    serde_json::from_value(json).map_err(|err| err.to_string())
}

#[test]
fn loads_variants_and_variant_requirements() -> Result<(), String> {
    let tree = load(tree_json(&json!({"node_id": 1, "effect_id": 12})))?;
    let parent = tree.node(1).ok_or("missing node 1")?;
    assert_eq!(
        parent.variant(12),
        Some(&NodeVariant {
            effect_id: 12,
            name: "Mutewind".to_owned(),
            stats: Vec::new(),
            icon: Some("Art/Mutewind.png".to_owned()),
            reminder_text: Vec::new(),
        })
    );
    assert!(parent.variant(13).is_none());
    let requirement = |id| tree.node(id).and_then(|node| node.variant_requirement);
    assert_eq!(
        requirement(2),
        Some(VariantRequirement {
            node_id: 1,
            effect_id: Some(12),
        })
    );
    assert_eq!(requirement(3).map(|r| r.effect_id), Some(None));
    assert_eq!(requirement(1), None);

    let reloaded = load(serde_json::to_value(&tree).map_err(|err| err.to_string())?)?;
    assert_eq!(reloaded, tree);
    Ok(())
}

#[test]
fn rejects_requirements_of_unknown_variants() {
    for requirement in [
        json!({"node_id": 1, "effect_id": 13}),
        json!({"node_id": 3, "effect_id": null}),
        json!({"node_id": 9, "effect_id": 11}),
    ] {
        assert_eq!(
            load(tree_json(&requirement)).err(),
            Some("node 2 needs an unknown variant".to_owned())
        );
    }
}

#[test]
fn attribute_options_need_one_of_their_unlocking_nodes() -> Result<(), String> {
    let tree = load(tree_json(&json!({"node_id": 1, "effect_id": 11})))?;
    let strength = tree.attribute_option("Strength").ok_or("no Strength")?;
    let damage = tree.attribute_option("Damage").ok_or("no Damage")?;
    assert!(tree.attribute_option("Defences").is_none());
    assert!(strength.is_unlocked(&[]));
    assert!(!damage.is_unlocked(&[1, 2]));
    assert!(damage.is_unlocked(&[1, 46454]));
    assert_eq!(
        damage,
        &AttributeOption {
            name: "Damage".to_owned(),
            stats: vec!["5% increased Damage".to_owned()],
            unlocked_by: vec![46454],
            icon: Some("Art/Damage.png".to_owned()),
        }
    );

    let mut legacy = tree_json(&json!({"node_id": 1, "effect_id": 11}));
    if let Some(object) = legacy.as_object_mut() {
        object.remove("attribute_options");
    }
    let legacy = load(legacy)?;
    assert_eq!(legacy.attribute_options, [] as [AttributeOption; 0]);
    let json = serde_json::to_value(&legacy).map_err(|err| err.to_string())?;
    assert!(json.get("attribute_options").is_none());
    Ok(())
}

#[test]
fn an_ascendancy_can_use_the_nodes_of_another_one() -> Result<(), String> {
    let mut json = tree_json(&json!({"node_id": 1, "effect_id": 11}));
    json["classes"] = json!([{
        "id": 1, "name": "Witch", "base_str": 7, "base_dex": 7, "base_int": 15, "start_node": null,
        "ascendancies": [
            {"id": "Lich", "name": "Lich"},
            {"id": "Abyssal Lich", "name": "Abyssal Lich", "node_ascendancy": "Lich"}
        ]
    }]);
    let tree = load(json)?;
    let owners: Vec<_> = tree.classes[0]
        .ascendancies
        .iter()
        .map(|asc| asc.node_ascendancy.as_deref())
        .collect();
    assert_eq!(owners, [None, Some("Lich")]);
    Ok(())
}
