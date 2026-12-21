//! "Copy tree", item copies, and the config copy from a compared build.

use pob_core::build_xml::ConfigInput;

use super::ComparedItemPlace;
use super::tests::{build_xml, loaded};
use crate::build_state::items::active_item_set_ref;
use crate::tests::edit::doc;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn ring(life: u32) -> String {
    format!("Rarity: UNIQUE\nBand\nGold Ring\nImplicits: 0\n+{life} to maximum Life")
}

fn items_xml(ring_text: &str) -> String {
    format!(
        "<Items activeItemSet=\"1\"><Item id=\"7\">{ring_text}</Item>\
         <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"7\"/></ItemSet></Items>"
    )
}

#[test]
fn copy_tree_adds_the_compared_spec_without_jewels() -> TestResult {
    let mut state = loaded(&build_xml(10, "1", ""))?;
    let compared = build_xml(20, "1,2", "").replace(
        "nodes=\"1,2\"/>",
        "nodes=\"1,2\"><Sockets><Socket nodeId=\"2\" itemId=\"7\"/></Sockets></Spec>",
    );
    state.add_compared_build(&compared, "Other")?;
    state.copy_compared_spec(0, false)?;
    let specs = &doc(&state)?.specs;
    assert_eq!(specs.len(), 3);
    assert_eq!(specs[2].title.as_deref(), Some("Main (Compared)"));
    assert_eq!(specs[2].nodes, [1, 2]);
    assert!(specs[2].sockets.is_empty());
    assert_eq!(doc(&state)?.active_spec, 1);
    state.copy_compared_spec(0, true)?;
    assert_eq!(doc(&state)?.active_spec, 4);
    state.undo()?;
    assert_eq!(doc(&state)?.specs.len(), 3);
    Ok(())
}

#[test]
fn copy_and_use_equips_the_item_in_one_undo_step() -> TestResult {
    let mut state = loaded(&build_xml(10, "1", ""))?;
    state.add_compared_build(&build_xml(20, "1", &items_xml(&ring(40))), "Other")?;
    let place = ComparedItemPlace::Slot("Ring 1".to_owned());
    state.copy_compared_item(0, &place, false)?;
    assert_eq!(doc(&state)?.items.len(), 1);
    assert!(active_item_set_ref(doc(&state)?).is_none_or(|set| set.slots.is_empty()));
    state.copy_compared_item(0, &place, true)?;
    let active = doc(&state)?;
    assert_eq!(active.items.len(), 2);
    assert_eq!(active.items[1].text, ring(40));
    let slot = active_item_set_ref(active).and_then(|set| set.slots.first());
    assert_eq!(
        slot.map(|slot| (slot.name.as_str(), slot.item_id)),
        Some(("Ring 1", 2))
    );
    state.undo()?;
    assert_eq!(doc(&state)?.items.len(), 1);
    let missing = ComparedItemPlace::Slot("Helmet".to_owned());
    assert!(state.copy_compared_item(0, &missing, true).is_err());
    Ok(())
}

#[test]
fn copy_config_sets_each_input_of_the_compared_config_set() -> TestResult {
    let mut state = loaded(&build_xml(10, "1", ""))?;
    state.set_config_number("enemyLevel".to_owned(), 80.0)?;
    state.add_compared_build(&build_xml(20, "1", ""), "Other")?;
    state.compared_build_mut(0)?.set_active_config_set(2)?;
    state.copy_compared_config(0)?;
    let set = &doc(&state)?.config_sets[0];
    assert!(set.inputs.contains(&ConfigInput::Number {
        name: "enemyLevel".to_owned(),
        value: 80.0
    }));
    assert!(set.inputs.contains(&ConfigInput::Bool {
        name: "usePowerCharges".to_owned(),
        value: true
    }));
    Ok(())
}

#[test]
fn the_equip_preview_has_the_stat_changes_of_the_compared_item() -> TestResult {
    let mut state = loaded(&build_xml(10, "1", &items_xml(&ring(20))))?;
    state.add_compared_build(&build_xml(10, "1", &items_xml(&ring(50))), "Other")?;
    let before = doc(&state)?.clone();
    let preview = state.preview_compared_item(0, &ComparedItemPlace::Slot("Ring 1".to_owned()))?;
    assert_eq!(preview.slot, "Ring 1");
    let life = preview
        .deltas
        .iter()
        .find(|delta| delta.stat == "Life")
        .ok_or("no Life change")?;
    assert_eq!(life.delta, 30.0);
    assert_eq!(doc(&state)?, &before);
    Ok(())
}
