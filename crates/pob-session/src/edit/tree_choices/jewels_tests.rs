//! Tests for the desktop command that sockets tree jewels.

use super::TreeChoice;
use crate::tests::loaded_state;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const XML: &str = "<PathOfBuilding><Build level=\"30\" className=\"Marauder\"/>\
    <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"1,2,5\"/></Tree>\
    <Items activeItemSet=\"1\">\
    <Item id=\"1\">Rarity: RARE\nBrood Eye\nCobalt Jewel\n+25 to Strength</Item>\
    <Item id=\"2\">Rarity: RARE\nDoom Bite\nSteel Ring\n+10 to Strength</Item>\
    <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"2\"/></ItemSet></Items></PathOfBuilding>";

const fn jewel(node_id: u32, item_id: Option<u32>) -> TreeChoice {
    TreeChoice::Jewel { node_id, item_id }
}

fn strength(view: &crate::BuildView) -> Option<f64> {
    view.stats.get("Str").copied()
}

#[test]
fn view_lists_allocated_sockets_and_jewel_items() -> TestResult {
    let state = loaded_state()?;
    state.import_build(XML)?;
    let view = state.build_view()?.ok_or("missing view")?;
    assert_eq!(view.jewel_sockets.len(), 1);
    let socket = &view.jewel_sockets[0];
    assert_eq!(
        (socket.node_id, socket.node_name.as_str(), socket.item_id),
        (5, "Small Jewel Socket", None)
    );
    let jewels: Vec<_> = view.jewel_items.iter().map(|item| item.id).collect();
    assert_eq!(jewels, [1]);
    Ok(())
}

#[test]
fn socketing_a_jewel_updates_view_and_stats_and_can_be_undone() -> TestResult {
    let state = loaded_state()?;
    state.import_build(XML)?;
    let base = state.build_view()?.ok_or("missing view")?;

    let socketed = state.make_tree_choice(&jewel(5, Some(1)))?;
    assert_eq!(socketed.jewel_sockets[0].item_id, Some(1));
    assert_eq!(
        socketed.jewel_sockets[0].item_title.as_deref(),
        Some("Brood Eye — Cobalt Jewel")
    );
    assert!(strength(&socketed) > strength(&base));

    let cleared = state.make_tree_choice(&jewel(5, None))?;
    assert_eq!(cleared.jewel_sockets[0].item_id, None);
    assert_eq!(strength(&cleared), strength(&base));

    let undone = state.undo_build()?;
    assert_eq!(undone.jewel_sockets[0].item_id, Some(1));
    Ok(())
}

#[test]
fn socketing_a_jewel_rejects_unallocated_nodes_and_unknown_items() -> TestResult {
    let state = loaded_state()?;
    assert!(state.make_tree_choice(&jewel(5, Some(1))).is_err());
    state.import_build(XML)?;
    assert!(state.make_tree_choice(&jewel(2, Some(1))).is_err());
    assert!(state.make_tree_choice(&jewel(5, Some(99))).is_err());
    Ok(())
}

#[test]
fn view_does_not_list_items_whose_mods_name_jewels() -> TestResult {
    let state = loaded_state()?;
    let xml = XML.replace(
        "<ItemSet",
        "<Item id=\"3\">Rarity: UNIQUE\nDarkness Enthroned\nStygian Vise\n\
         75% increased Effect of Socketed Abyss Jewels</Item><ItemSet",
    );
    state.import_build(&xml)?;
    let view = state.build_view()?.ok_or("missing view")?;
    let jewels: Vec<_> = view.jewel_items.iter().map(|item| item.id).collect();
    assert_eq!(jewels, [1]);
    assert!(state.make_tree_choice(&jewel(5, Some(3))).is_err());
    Ok(())
}
