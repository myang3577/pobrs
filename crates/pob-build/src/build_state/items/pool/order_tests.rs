//! The order of the item list, which a drag changes and the saved file keeps.

use pob_core::Game;

use crate::tests::edit::{doc, state_with};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn ids(state: &crate::BuildState) -> Result<Vec<u32>, Box<dyn std::error::Error>> {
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
    state.load_game_data(crate::tests::game_data_with_bases(Game::Poe1)?);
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

const SLOT_ORDER_XML: &str = r#"<PathOfBuilding>
  <Build className="Marauder" level="1"/>
  <Tree activeSpec="1">
    <Spec classId="1" nodes="100,200">
      <Sockets>
        <Socket nodeId="200" itemId="1"/>
        <Socket nodeId="100" itemId="2"/>
        <Socket nodeId="50" itemId="4"/>
      </Sockets>
    </Spec>
  </Tree>
  <Items activeItemSet="1">
    <Item id="1">Rarity: RARE
Alpha Eye
Cobalt Jewel</Item>
    <Item id="2">Rarity: RARE
Zeta Eye
Cobalt Jewel</Item>
    <Item id="3">Rarity: RARE
Beta Eye
Cobalt Jewel</Item>
    <Item id="4">Rarity: RARE
Gamma Eye
Cobalt Jewel</Item>
    <Item id="5">Rarity: RARE
Alpha Edge
Rusted Sword</Item>
    <Item id="6">Rarity: RARE
Zeta Edge
Rusted Sword</Item>
    <ItemSet id="1">
      <Slot name="Weapon 2" itemId="5"/>
      <Slot name="Weapon 1 Swap" itemId="6"/>
    </ItemSet>
    <ItemSet id="2" title="Other">
      <Slot name="Weapon 1" itemId="6"/>
      <Slot name="Weapon 1 Abyssal Socket 1" itemId="3"/>
    </ItemSet>
  </Items>
</PathOfBuilding>"#;

#[test]
fn sort_item_list_follows_the_upstream_slot_list() -> TestResult {
    let mut state = state_with(SLOT_ORDER_XML)?;
    state.sort_item_list()?;
    // `Weapon 1 Swap` is before `Weapon 2`. Socketed jewels of allocated nodes follow by node ID,
    // then the other jewels by name.
    assert_eq!(ids(&state)?, [6, 5, 2, 1, 3, 4]);
    Ok(())
}

#[test]
fn first_equipped_slots_name_the_upstream_slot_label_and_item_set() -> TestResult {
    let state = state_with(SLOT_ORDER_XML)?;
    let equipped = crate::first_equipped_slots(doc(&state)?, None);
    let labels: Vec<_> = (1..=6)
        .map(|id| {
            equipped
                .get(&id)
                .map(|slot| (slot.label.as_str(), slot.item_set))
        })
        .collect();
    // The slot list checks each slot in every item set before the next slot, so the `Weapon 1` of
    // the other set comes before the `Weapon 1 Swap` of the active set. The abyssal socket is
    // inactive because the `Weapon 1` of the active set has none.
    assert_eq!(
        labels,
        [
            Some(("Socket", None)),
            Some(("Socket", None)),
            None,
            None,
            Some(("Weapon 2", None)),
            Some(("Weapon 1", Some(2))),
        ]
    );
    Ok(())
}
