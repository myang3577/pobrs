//! The order of the item list, which a drag changes and the saved file keeps.

use crate::edit_tests::{doc, state_with};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn ids(state: &crate::AppState) -> Result<Vec<u32>, Box<dyn std::error::Error>> {
    Ok(doc(state)?.items.iter().map(|item| item.id).collect())
}

#[test]
fn a_drag_moves_an_item_before_another_or_to_the_end() -> TestResult {
    let mut state =
        state_with("<PathOfBuilding><Build className=\"Marauder\" level=\"1\"/></PathOfBuilding>")?;
    for base in ["Iron Ring", "Coral Ring", "Gold Ring"] {
        state.add_item(&format!("Rarity: NORMAL\n{base}"))?;
    }
    let [first, second, third] = ids(&state)?[..] else {
        return Err("expected three items".into());
    };

    state.move_item(third, Some(first))?;
    assert_eq!(ids(&state)?, [third, first, second]);
    state.move_item(third, Some(second))?;
    assert_eq!(ids(&state)?, [first, third, second]);
    state.move_item(first, None)?;
    assert_eq!(ids(&state)?, [third, second, first]);

    assert!(state.move_item(first, Some(99)).is_err());
    assert_eq!(ids(&state)?, [third, second, first]);
    state.undo()?;
    assert_eq!(ids(&state)?, [first, third, second]);
    Ok(())
}

#[test]
fn sort_item_list_orders_by_slot_equipped_status_and_name_with_undo() -> TestResult {
    let mut state =
        state_with("<PathOfBuilding><Build className=\"Marauder\" level=\"1\"/></PathOfBuilding>")?;
    let jewel = state.add_item("Rarity: RARE\nAlpha Jewel\nCobalt Jewel")?;
    let belt = state.add_item("Rarity: RARE\nZebra Belt\nLeather Belt")?;
    let ring_unequipped = state.add_item("Rarity: RARE\nAlpha Ring\nIron Ring")?;
    let ring_equipped = state.add_item("Rarity: RARE\nOmega Ring\nSteel Ring")?;
    let helm = state.add_item("Rarity: RARE\nIron Helm\nIron Hat")?;
    state.equip_pool_item(ring_equipped, "Ring 1")?;

    let before = ids(&state)?;
    state.sort_item_list()?;
    assert_eq!(
        ids(&state)?,
        [helm, ring_equipped, ring_unequipped, belt, jewel]
    );

    state.undo()?;
    assert_eq!(ids(&state)?, before);
    Ok(())
}
