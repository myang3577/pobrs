//! The slots of each side, with the bases and modifiers that allow more or fewer.

use pob_core::Game;
use pob_data_gen::game_data::ItemAffixDef;
use serde_json::from_value;

use super::fixtures::{MODS, affix_def, id_of, ring, rules};
use crate::Crafting;
use crate::item::{CraftItem, ItemMod, ModKind, Rarity};
use crate::pool::Slot;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A ring with the implicit text `implicit`.
fn ring_with(implicit: &str) -> Result<Crafting, Box<dyn std::error::Error>> {
    let mut ring = ring()?;
    ring.implicit = Some(implicit.to_owned());
    let affixes: Vec<ItemAffixDef> = MODS.iter().map(affix_def).collect();
    Ok(Crafting::new(
        rules(Game::Poe1, MODS),
        &[ring],
        &from_value(pob_fixtures::item_types("poe1"))?,
        &affixes,
    )?)
}

fn open(crafting: &Crafting, rarity: Rarity) -> [usize; 2] {
    let item = CraftItem {
        rarity,
        ..CraftItem::new(0, 100)
    };
    Slot::ALL.map(|slot| crafting.open_slots(&item, slot))
}

#[test]
fn the_implicit_text_of_a_base_changes_the_slots() -> TestResult {
    let dusk = ring_with("+1 Prefix Modifier allowed\n-1 Suffix Modifier allowed")?;
    assert_eq!(open(&dusk, Rarity::Rare), [3 + 1, 3 - 1]);
    assert_eq!(open(&dusk, Rarity::Magic), [1 + 1, 0]);
    assert_eq!(open(&dusk, Rarity::Normal), [0, 0]);
    let ratcheting = ring_with(
        "-3 Prefix Modifiers allowed\n+3 Suffix Modifiers allowed\n\
         Implicit Modifiers Cannot Be Changed",
    )?;
    assert_eq!(open(&ratcheting, Rarity::Rare), [0, 3 + 3]);
    // Magic items have 1 - 3 prefixes, and a side has at least 0.
    assert_eq!(open(&ratcheting, Rarity::Magic), [0, 1 + 3]);
    Ok(())
}

#[test]
fn an_item_is_valid_up_to_the_changed_limit() -> TestResult {
    let dusk = ring_with("+1 Prefix Modifier allowed\n-1 Suffix Modifier allowed")?;
    let known = |(id, slot)| ItemMod::Known {
        affix: id_of(id),
        slot,
        kind: ModKind::Rolled,
        fractured: false,
    };
    let mut item = CraftItem {
        rarity: Rarity::Rare,
        mods: [("Cold", Slot::Suffix), ("Speed", Slot::Suffix)]
            .map(known)
            .to_vec(),
        ..CraftItem::new(0, 100)
    };
    assert!(dusk.is_valid(&item));
    item.mods.push(known(("Caster", Slot::Suffix)));
    assert!(!dusk.is_valid(&item));
    // The limit does not grow with the number of modifiers.
    assert_eq!(dusk.open_slots(&item, Slot::Suffix), 0);
    assert_eq!(dusk.slot_limit(&item, Slot::Suffix), 3 - 1);
    Ok(())
}
