//! The affix slots of a crafted item: the "Prefix:" and "Suffix:" drop-downs of upstream with
//! their "Roll:" sliders.

use pob_core::Game;
use serde_json::json;

use crate::build_state::items::craft::tests::affix::{load_affix_data, poe1_affixes, poe1_bases};
use crate::build_state::items::craft::tests::sources::{affix, base};
use crate::build_state::items::craft::tests::{TestResult, craft_build, raw};
use crate::{
    AffixSlotPatch, ApplyAffixRequest, BuildError, BuildState, ItemAffixSlot,
    item_craft_state_with_data,
};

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
pub(super) type Slots = Vec<(Option<String>, Vec<f64>)>;

pub(super) fn game_slots(
    state: &BuildState,
    game: Game,
) -> Result<Slots, Box<dyn std::error::Error>> {
    let game_data = state.game_data(game).ok_or("no game data")?;
    Ok(
        item_craft_state_with_data(game, raw(state)?, Some(game_data))
            .affix_slots
            .into_iter()
            .map(
                |ItemAffixSlot {
                     affix_id, ranges, ..
                 }| (affix_id, ranges),
            )
            .collect(),
    )
}

fn slots(state: &BuildState) -> Result<Slots, Box<dyn std::error::Error>> {
    game_slots(state, Game::Poe1)
}

pub(super) fn set_rolls(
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
pub(super) fn slot(id: &str, ranges: &[f64]) -> (Option<String>, Vec<f64>) {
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

/// A crafted `PoE` 2 ring with `lines`, whose fire and cold affixes are of one family.
fn family_ring(lines: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = craft_build(
        Game::Poe2,
        &format!(
            "Rarity: RARE\nDoom Loop\nGold Ring\nCrafted: true\nItem Level: 84\nImplicits: 0\n{lines}"
        ),
    )?;
    let resistance = |id, line, level: u16| {
        affix(
            id,
            "explicit",
            "suffix",
            line,
            &json!({"weight_keys": ["ring"], "weight_vals": [1], "level": level,
                "group": line.rsplit(' ').nth(1), "families": ["Resistance"]}),
        )
    };
    let affixes = json!([
        resistance("Fire1", "+(5-9)% to Fire Resistance", 1),
        resistance("Fire2", "+(10-14)% to Fire Resistance", 10),
        resistance("Cold1", "+(5-9)% to Cold Resistance", 1),
    ]);
    let bases = json!([base("Gold Ring", "Ring", None, &["ring", "default"])]);
    load_affix_data(&mut state, Game::Poe2, bases, affixes)?;
    Ok(state)
}

#[test]
fn a_slot_rejects_the_family_of_another_slot_but_keeps_its_own_affix() -> TestResult {
    let mut state = family_ring("+7% to Fire Resistance")?;
    assert!(set(&mut state, 4, Some("Cold1"), 0.5).is_err());
    set(&mut state, 3, Some("Cold1"), 0.5)?;

    // The text of an item can already have both affixes.
    let mut state = family_ring("+7% to Fire Resistance\n+7% to Cold Resistance")?;
    set(&mut state, 3, Some("Fire2"), 0.5)?;
    assert_eq!(slots_of(&state, 3..5)?, ["Fire2", "Cold1"]);
    Ok(())
}

fn slots_of(
    state: &BuildState,
    range: std::ops::Range<usize>,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    Ok(game_slots(state, Game::Poe2)?[range]
        .iter()
        .filter_map(|(id, _)| id.clone())
        .collect())
}

#[test]
fn an_added_modifier_can_be_of_the_family_of_an_affix() -> TestResult {
    let mut state = family_ring("+7% to Fire Resistance")?;
    let request = ApplyAffixRequest {
        affix_id: "Cold1".to_owned(),
        tag: None,
    };
    state.apply_item_affix(1, &request)?;
    assert_eq!(slots_of(&state, 3..5)?, ["Fire1", "Cold1"]);
    Ok(())
}
