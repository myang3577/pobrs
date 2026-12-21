//! The affix slots of a crafted item: the "Prefix:" and "Suffix:" drop-downs of upstream with
//! their "Roll:" sliders.

use pob_core::Game;
use serde_json::json;

use crate::build_state::items::craft::tests::affix::{load_affix_data, poe1_affixes, poe1_bases};
use crate::build_state::items::craft::tests::sources::{affix as sources_affix, base, weights};
use crate::build_state::items::craft::tests::{TestResult, craft_build, raw};
use crate::{AffixSlotPatch, BuildError, BuildState, ItemAffixSlot, item_craft_state_with_data};

fn crafted_ring() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: RARE\nDoom Loop\nDiamond Ring\nCrafted: true\nItem Level: 84\nImplicits: 0\n\
         {range:0.25}+(70-79) to maximum Life\n+15 to Strength",
    )?;
    load_affix_data(&mut state, Game::Poe1, poe1_bases(), poe1_affixes())?;
    Ok(state)
}

/// The affix and the rolls of each slot.
type Slots = Vec<(Option<String>, Vec<f64>)>;

fn game_slots(state: &BuildState, game: Game) -> Result<Slots, Box<dyn std::error::Error>> {
    let data = &state.game_data(game).ok_or("no game data")?.data;
    Ok(item_craft_state_with_data(game, raw(state)?, Some(data))
        .affix_slots
        .into_iter()
        .map(
            |ItemAffixSlot {
                 affix_id, ranges, ..
             }| (affix_id, ranges),
        )
        .collect())
}

fn slots(state: &BuildState) -> Result<Slots, Box<dyn std::error::Error>> {
    game_slots(state, Game::Poe1)
}

fn set_rolls(
    state: &mut BuildState,
    slot: usize,
    affix_id: Option<&str>,
    ranges: &[f64],
) -> TestResult {
    state.set_item_affix_slot(
        1,
        &AffixSlotPatch {
            slot,
            affix_id: affix_id.map(str::to_owned),
            ranges: ranges.to_vec(),
        },
    )?;
    Ok(())
}

fn set(state: &mut BuildState, slot: usize, affix_id: Option<&str>, range: f64) -> TestResult {
    set_rolls(state, slot, affix_id, &[range])
}

/// The slot of affix `id` with `ranges`.
fn slot(id: &str, ranges: &[f64]) -> (Option<String>, Vec<f64>) {
    (Some(id.to_owned()), ranges.to_vec())
}

#[test]
fn a_crafted_rare_has_three_prefix_and_three_suffix_slots_with_their_rolls() -> TestResult {
    let state = crafted_ring()?;
    assert_eq!(
        slots(&state)?,
        [
            slot("IncreasedLife8", &[0.25]),
            (None, vec![0.5]),
            (None, vec![0.5]),
            // +15 sits in the middle of +(13-17).
            slot("Strength2", &[0.5]),
            (None, vec![0.5]),
            (None, vec![0.5]),
        ]
    );
    let plain = craft_build(
        Game::Poe1,
        "Rarity: RARE\nDoom Loop\nDiamond Ring\nImplicits: 0\n+15 to Strength",
    )?;
    assert_eq!(slots(&plain)?, []);
    Ok(())
}

#[test]
fn a_slot_takes_an_affix_in_place_and_empties() -> TestResult {
    let mut state = crafted_ring()?;
    set(&mut state, 1, Some("HybridLifeMana"), 1.0)?;
    set(&mut state, 0, Some("IncreasedLife1"), 0.0)?;
    let text = &raw(&state)?.text;
    assert!(text.contains("{range:0}+(10-19) to maximum Life"));
    assert!(text.contains("{range:1}+(20-30) to maximum Life"));
    assert!(text.contains("Prefix: IncreasedLife1\nPrefix: HybridLifeMana\nPrefix: None"));
    assert_eq!(
        slots(&state)?[..2],
        [
            slot("IncreasedLife1", &[0.0]),
            slot("HybridLifeMana", &[1.0]),
        ]
    );

    set(&mut state, 3, None, 0.5)?;
    assert!(!raw(&state)?.text.contains("to Strength"));
    assert_eq!(slots(&state)?[3], (None, vec![0.5]));
    Ok(())
}

#[test]
fn a_slot_rejects_the_group_of_another_slot_and_other_items() -> TestResult {
    let mut state = crafted_ring()?;
    // Slot 0 has the life group, and a suffix slot cannot take a prefix.
    for (slot, affix) in [(1, "IncreasedLife1"), (3, "HybridLifeMana")] {
        assert!(matches!(
            set(&mut state, slot, Some(affix), 0.5)
                .map_err(|err| err.downcast::<BuildError>().map(|err| *err)),
            Err(Ok(BuildError::InvalidInput(_)))
        ));
    }
    let mut plain = craft_build(
        Game::Poe1,
        "Rarity: RARE\nDoom Loop\nDiamond Ring\nImplicits: 0\n+15 to Strength",
    )?;
    load_affix_data(&mut plain, Game::Poe1, poe1_bases(), poe1_affixes())?;
    assert!(set(&mut plain, 0, Some("IncreasedLife1"), 0.5).is_err());
    Ok(())
}

#[test]
fn each_value_of_a_poe2_affix_has_its_own_roll() -> TestResult {
    let mut state = craft_build(
        Game::Poe2,
        "Rarity: RARE\nDoom Loop\nGold Ring\nCrafted: true\nItem Level: 84\nImplicits: 0\n\
         {range:0.5}Adds (5-8) to (10-16) Fire Damage to Attacks",
    )?;
    let bases = json!([base("Gold Ring", "Ring", None, &["ring", "default"])]);
    let fire = sources_affix(
        "FireDamage1",
        "explicit",
        "prefix",
        "Adds (5-8) to (10-16) Fire Damage to Attacks",
        &weights("ring"),
    );
    load_affix_data(&mut state, Game::Poe2, bases, json!([fire]))?;
    let mut game_data = state
        .game_data(Game::Poe2)
        .cloned()
        .ok_or("missing game data")?;
    let mut bundle = serde_json::to_value(&game_data.data)?;
    let value = json!({"scalable": true, "formats": []});
    bundle["mod_scalability"] = json!({"Adds # to # Fire Damage to Attacks": [value, value]});
    game_data.data = serde_json::from_value(bundle)?;
    state.load_game_data(game_data);
    assert_eq!(
        game_slots(&state, Game::Poe2)?[0],
        slot("FireDamage1", &[0.5, 0.5])
    );

    set_rolls(&mut state, 0, Some("FireDamage1"), &[0.0, 0.5])?;
    assert!(
        raw(&state)?
            .text
            .contains("Adds 5 to 13 Fire Damage to Attacks")
    );
    assert_eq!(
        game_slots(&state, Game::Poe2)?[0],
        slot("FireDamage1", &[0.0, 0.5])
    );
    set_rolls(&mut state, 0, Some("FireDamage1"), &[1.0])?;
    assert!(
        raw(&state)?
            .text
            .contains("{range:1}Adds (5-8) to (10-16) Fire Damage to Attacks")
    );
    assert_eq!(
        game_slots(&state, Game::Poe2)?[0],
        slot("FireDamage1", &[1.0, 1.0])
    );
    Ok(())
}
