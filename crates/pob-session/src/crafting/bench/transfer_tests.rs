//! Tests of the way of an item from the build to the bench and back, on the committed game data.

use std::sync::Arc;

use pob_core::Game;

use super::CraftingBench;
use super::tests::{RING, apply};
use crate::BuildSession;
use crate::crafting::tests::{TestResult, base, shipped};
use crate::tests::test_state;

/// A session with [`RING`] as item 1 of a new build, and a bench with a changed copy of it.
fn crafted_ring() -> Result<(BuildSession, CraftingBench), Box<dyn std::error::Error>> {
    let session = test_state();
    session.new_build(Game::Poe1)?;
    session.add_item(RING)?;
    let mut bench = session.craft_build_item(&shipped(Game::Poe1)?, 1, 9)?;
    apply(&mut bench, "Chaos Orb")?;
    Ok((session, bench))
}

fn item_texts(session: &BuildSession) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let state = session.lock()?;
    let doc = state.active_build().ok_or("no build")?;
    Ok(doc.items.iter().map(|item| item.text.clone()).collect())
}

#[test]
fn a_replaced_item_leaves_the_slot_that_refuses_its_new_base() -> TestResult {
    let crafting = shipped(Game::Poe1)?;
    let session = test_state();
    session.new_build(Game::Poe1)?;
    session.add_item(RING)?;
    session.lock()?.equip_pool_item(1, "Ring 1")?;
    let equipped = || -> Result<bool, Box<dyn std::error::Error>> {
        let state = session.lock()?;
        let doc = state.active_build().ok_or("no build")?;
        let mut slots = doc.item_sets.iter().flat_map(|set| &set.slots);
        Ok(slots.any(|slot| slot.item_id == 1))
    };
    let mut bench = session.craft_build_item(&crafting, 1, 9)?;
    session.replace_crafted_item(&bench)?;
    assert!(equipped()?);
    bench.set_base(base(&crafting, "Cobalt Jewel")?)?;
    session.replace_crafted_item(&bench)?;
    assert!(!equipped()?);
    session.lock()?.undo()?;
    assert!(equipped()?);
    Ok(())
}

#[test]
fn a_build_item_goes_to_the_bench_and_back_as_one_undo_step() -> TestResult {
    let crafting = shipped(Game::Poe1)?;
    let session = test_state();
    session.new_build(Game::Poe1)?;
    session.add_item(RING)?;
    let old = item_texts(&session)?;
    let mut bench = session.craft_build_item(&crafting, 1, 9)?;
    apply(&mut bench, "Chaos Orb")?;
    session.replace_crafted_item(&bench)?;
    let new = item_texts(&session)?;
    assert_eq!(new.len(), 1);
    for kept in [
        "Doom Loop",
        "Quality: 20",
        "Quantity of Gold",
        "{fractured}",
    ] {
        assert!(new[0].contains(kept), "{}", new[0]);
    }
    let read = CraftingBench::from_text(Arc::clone(&crafting), &new[0], 1)?;
    assert_eq!(read.mods().len(), bench.mods().len());
    session.lock()?.undo()?;
    assert_eq!(item_texts(&session)?, old);

    session.add_crafted_item(&bench)?;
    assert_eq!(item_texts(&session)?.len(), 2);
    assert!(session.craft_build_item(&crafting, 9, 9).is_err());
    assert!(
        session
            .craft_build_item(&shipped(Game::Poe2)?, 1, 9)
            .is_err()
    );
    session.new_build(Game::Poe1)?;
    assert!(session.replace_crafted_item(&bench).is_err());
    Ok(())
}

#[test]
fn an_item_goes_back_after_a_game_switch_and_back() -> TestResult {
    let (session, bench) = crafted_ring()?;
    let old = item_texts(&session)?;
    session.switch_game(Game::Poe2)?;
    assert!(session.replace_crafted_item(&bench).is_err());
    session.switch_game(Game::Poe1)?;
    session.replace_crafted_item(&bench)?;
    assert_ne!(item_texts(&session)?, old);
    Ok(())
}

#[test]
fn an_item_does_not_replace_a_new_item_with_the_same_id() -> TestResult {
    let (session, bench) = crafted_ring()?;
    session.delete_item(1)?;
    assert!(session.replace_crafted_item(&bench).is_err());
    session.add_item("Rarity: RARE\nOther Loop\nTwo-Stone Ring\nItem Level: 84\nImplicits: 0")?;
    assert!(
        session
            .lock()?
            .active_build()
            .is_some_and(|doc| doc.items[0].id == 1)
    );
    let other = item_texts(&session)?;
    assert!(session.replace_crafted_item(&bench).is_err());
    assert_eq!(item_texts(&session)?, other);
    Ok(())
}

#[test]
fn an_item_does_not_replace_an_edit_of_the_build_item() -> TestResult {
    let (session, bench) = crafted_ring()?;
    let edited = RING.replace("Quality: 20", "Quality: 10");
    session.lock()?.set_item_text(1, &edited)?;
    let edited = item_texts(&session)?;
    assert!(session.replace_crafted_item(&bench).is_err());
    assert_eq!(item_texts(&session)?, edited);
    Ok(())
}

#[test]
fn an_item_replaces_the_build_item_again_and_after_an_undo() -> TestResult {
    let (session, mut bench) = crafted_ring()?;
    session.replace_crafted_item(&bench.clone())?;
    apply(&mut bench, "Chaos Orb")?;
    session.replace_crafted_item(&bench.clone())?;
    let last = item_texts(&session)?;
    session.undo_build()?;
    assert_ne!(item_texts(&session)?, last);
    session.replace_crafted_item(&bench)?;
    assert_eq!(item_texts(&session)?, last);
    Ok(())
}
