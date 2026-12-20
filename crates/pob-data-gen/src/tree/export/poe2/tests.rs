use std::collections::BTreeMap;

use super::{convert, source::SourceTree};
use crate::tree::VariantRequirement;

fn tree(distance: i32) -> Result<crate::tree::PassiveTreeData, String> {
    let source: SourceTree =
        serde_json::from_str(include_str!("fixtures/tree.json")).map_err(|err| err.to_string())?;
    convert(
        "1_0",
        "test",
        &source,
        &BTreeMap::from([("Witch3".to_owned(), distance)]),
    )
}

#[test]
fn keeps_choices_and_image_constraints_out_of_the_graph() -> Result<(), String> {
    let tree = tree(100)?;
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
    let close = tree(100)?;
    let far = tree(150)?;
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
