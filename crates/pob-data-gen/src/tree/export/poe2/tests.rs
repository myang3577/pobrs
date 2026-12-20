use std::collections::BTreeMap;

use super::{
    convert,
    source::{Overrides, SourceTree},
};
use crate::tree::VariantRequirement;

fn source() -> Result<SourceTree, String> {
    serde_json::from_str(include_str!("fixtures/tree.json")).map_err(|err| err.to_string())
}

fn tree(source: &SourceTree, distance: i32) -> Result<crate::tree::PassiveTreeData, String> {
    convert(
        "1_0",
        "test",
        source,
        &BTreeMap::from([("Witch3".to_owned(), distance)]),
    )
}

#[test]
fn keeps_choices_and_image_constraints_out_of_the_graph() -> Result<(), String> {
    let tree = tree(&source()?, 100)?;
    let choice = tree.node(120).ok_or("missing choice node")?;
    assert_eq!(choice.in_edges, [100, 121]);
    assert_eq!(choice.out_edges, [] as [u32; 0]);
    assert!(choice.connection_orbits.is_empty());
    assert_eq!(choice.variants[0].stats, ["+10 to Spirit"]);
    assert_eq!(choice.options["Witch"].name, "Spirit");

    let passive = tree.node(121).ok_or("missing variant passive")?;
    assert_eq!(passive.unlock_nodes, [] as [u32; 0]);
    assert_eq!(
        passive.variant_requirement,
        Some(VariantRequirement {
            node_id: 120,
            effect_id: Some(900)
        })
    );

    assert!(tree.node(122).is_none());
    assert_eq!(tree.image_nodes[0].unlock_nodes, [121]);
    assert_eq!(tree.groups[1].nodes, [120, 121]);
    Ok(())
}

#[test]
fn uses_game_distance_and_shares_the_lich_background() -> Result<(), String> {
    let source = source()?;
    let close = tree(&source, 100)?;
    let far = tree(&source, 150)?;
    assert_eq!(close.classes[0].start_node, Some(100));
    assert!((far.groups[2].x - close.groups[2].x - 50.0).abs() < 0.01);
    let ascendancies = &close.classes[0].ascendancies;
    let lich = ascendancies[0]
        .background
        .as_ref()
        .ok_or("missing Lich background")?;
    let abyssal = ascendancies[1]
        .background
        .as_ref()
        .ok_or("missing Abyssal Lich background")?;
    assert_eq!((lich.x, lich.y), (abyssal.x, abyssal.y));
    assert_eq!(ascendancies[1].node_ascendancy.as_deref(), Some("Lich"));
    Ok(())
}

#[test]
fn rejects_class_reference_to_missing_override() -> Result<(), String> {
    let mut source = source()?;
    source.classes[0].override_pairs.insert(120, 901);
    assert_eq!(
        tree(&source, 100).err().as_deref(),
        Some("Witch passive 120: missing passive skill override 901")
    );
    Ok(())
}

#[test]
fn rejects_ascendancy_reference_to_empty_override() -> Result<(), String> {
    let mut source = source()?;
    source.classes[0].ascendancies[1]
        .override_pairs
        .insert(130, 901);
    source
        .skill_overrides
        .insert(901, Overrides::Many(Vec::new()));
    assert_eq!(
        tree(&source, 100).err().as_deref(),
        Some("Abyssal Lich passive 130: missing passive skill override 901")
    );
    Ok(())
}

#[test]
fn rejects_variant_node_without_effects_field() -> Result<(), String> {
    let mut fixture: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/tree.json")).map_err(|err| err.to_string())?;
    fixture["nodes"]["120"] =
        serde_json::from_str(include_str!("fixtures/missing-variant-effects.json"))
            .map_err(|err| err.to_string())?;
    let source = serde_json::from_value(fixture).map_err(|err| err.to_string())?;
    assert_eq!(
        tree(&source, 100).err().as_deref(),
        Some("node 120 has no variantEffects field")
    );
    Ok(())
}

#[test]
fn infers_shared_nodes_from_ascendancy_overrides() -> Result<(), String> {
    let mut source = source()?;
    let replacement = &mut source.classes[0].ascendancies[1];
    replacement.name = Some("Renamed Lich".to_owned());
    replacement.override_pairs.insert(130, 900);
    let tree = tree(&source, 100)?;

    let ascendancy = &tree.classes[0].ascendancies[1];
    assert_eq!(ascendancy.name, "Renamed Lich");
    assert_eq!(ascendancy.node_ascendancy.as_deref(), Some("Lich"));
    let passive = tree.node(130).ok_or("missing shared passive")?;
    assert_eq!(passive.options["Renamed Lich"].stats, ["+10 to Spirit"]);
    Ok(())
}
