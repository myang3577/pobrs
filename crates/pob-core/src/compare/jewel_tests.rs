//! The jewel diff of tree specs and builds (`compareJewelsEqual` of `PassiveTreeView.lua`).

use std::collections::BTreeMap;

use super::*;
use crate::build_xml::{BuildDocument, BuildXmlError, TreeSpec};

fn spec(nodes: &[u32], sockets: &[(u32, u32)]) -> TreeSpec {
    TreeSpec {
        nodes: nodes.to_vec(),
        sockets: sockets.iter().copied().collect::<BTreeMap<_, _>>(),
        ..TreeSpec::default()
    }
}

#[test]
fn sockets_that_both_specs_allocate_with_other_jewels_differ() {
    // Socket 1: same jewel. 2: other jewel. 3: jewel in the base only. 4: allocated in the base
    // only. 5: empty in both.
    let base = spec(&[1, 2, 3, 4, 5], &[(1, 10), (2, 20), (3, 30), (4, 40)]);
    let target = spec(&[1, 2, 3, 5], &[(1, 10), (2, 21)]);
    let diff = compare_tree_specs(&base, &target);
    assert_eq!(diff.changed_jewels, [2, 3]);
    assert!(!diff.is_empty());
    assert_eq!(
        compare_tree_specs(&base, &base).changed_jewels,
        Vec::<u32>::new()
    );
}

fn build(item_id: u32, jewel: &str) -> Result<BuildDocument, BuildXmlError> {
    BuildDocument::parse(&format!(
        "<PathOfBuilding><Build level=\"1\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,2\">\
         <Sockets><Socket nodeId=\"2\" itemId=\"{item_id}\"/></Sockets></Spec></Tree>\
         <Items activeItemSet=\"1\"><Item id=\"{item_id}\">{jewel}</Item>\
         <ItemSet id=\"1\"/></Items></PathOfBuilding>"
    ))
}

#[test]
fn jewels_of_two_builds_compare_by_their_text() -> Result<(), BuildXmlError> {
    let ruby = "Rarity: MAGIC\nRuby of Life\nCrimson Jewel\n+5 to maximum Life";
    let base = build(1, ruby)?;
    let same = build(7, ruby)?;
    let other = build(
        1,
        "Rarity: MAGIC\nRuby of Mana\nCrimson Jewel\n+5 to maximum Mana",
    )?;
    let changed = |target: &BuildDocument| compare_builds(&base, target, None, None).tree;
    assert_eq!(changed(&same).changed_jewels, Vec::<u32>::new());
    assert_eq!(changed(&other).changed_jewels, [2]);
    Ok(())
}
