//! The rolls that the values of a line give, and the rolls of a `PoE` 2 affix whose values roll
//! separately: one slider for each value, saved on the `Prefix:` line as upstream
//! `ItemClass:BuildRaw` writes them.

use std::collections::BTreeSet;

use pob_core::Game;
use pob_core::mod_scalability::Roll;
use serde_json::json;

use super::matching::{line_rolls, roll_count};
use super::slots_tests::{game_slots, set_rolls, slot};
use crate::build_state::items::craft::tests::affix::load_affix_data;
use crate::build_state::items::craft::tests::sources::{affix, base, weights};
use crate::build_state::items::craft::tests::{TestResult, craft_build, raw, set_bundle_fields};
use crate::{BuildError, BuildState, item_craft_state_with_data};

/// A crafted `PoE` 2 ring with added fire damage at roll 0.5. The game data can roll each value of
/// the fire damage, but not of the cold damage.
fn fire_ring() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = craft_build(
        Game::Poe2,
        "Rarity: RARE\nDoom Loop\nGold Ring\nCrafted: true\nItem Level: 84\nImplicits: 0\n\
         {range:0.5}Adds (5-8) to (10-16) Fire Damage to Attacks",
    )?;
    let bases = json!([base("Gold Ring", "Ring", None, &["ring", "default"])]);
    let damage = |id, element| {
        affix(
            id,
            "explicit",
            "prefix",
            &format!("Adds (5-8) to (10-16) {element} Damage to Attacks"),
            &weights("ring"),
        )
    };
    let affixes = json!([damage("FireDamage1", "Fire"), damage("ColdDamage1", "Cold")]);
    load_affix_data(&mut state, Game::Poe2, bases, affixes)?;
    let value = json!({"scalable": true, "formats": []});
    set_bundle_fields(
        &mut state,
        Game::Poe2,
        &json!({"mod_scalability": {"Adds # to # Fire Damage to Attacks": [value, value]}}),
    )?;
    Ok(state)
}

fn slots(state: &BuildState) -> Result<super::slots_tests::Slots, Box<dyn std::error::Error>> {
    game_slots(state, Game::Poe2)
}

fn is_invalid(result: TestResult) -> bool {
    matches!(
        result.map_err(|err| err.downcast::<BuildError>().map(|err| *err)),
        Err(Ok(BuildError::InvalidInput(_)))
    )
}

#[test]
fn each_value_of_a_poe2_affix_has_its_own_roll() -> TestResult {
    let mut state = fire_ring()?;
    assert_eq!(slots(&state)?[0], slot("FireDamage1", &[0.5, 0.5]));

    set_rolls(&mut state, 0, Some("FireDamage1"), &[0.0, 0.5])?;
    let text = &raw(&state)?.text;
    assert!(text.contains("Adds 5 to 13 Fire Damage to Attacks"));
    assert!(text.contains("Prefix: {range:0,0.5}FireDamage1"));
    assert_eq!(slots(&state)?[0], slot("FireDamage1", &[0.0, 0.5]));

    set_rolls(&mut state, 0, Some("FireDamage1"), &[1.0])?;
    let text = &raw(&state)?.text;
    assert!(text.contains("{range:1}Adds (5-8) to (10-16) Fire Damage to Attacks"));
    assert!(text.contains("Prefix: FireDamage1"));
    assert_eq!(slots(&state)?[0], slot("FireDamage1", &[1.0, 1.0]));
    Ok(())
}

#[test]
fn rolls_between_whole_values_survive_on_the_prefix_line() -> TestResult {
    let mut state = fire_ring()?;
    // 5.9 and 12.7 round to 6 and 13, which sit at rolls 0.333 and 0.5.
    set_rolls(&mut state, 0, Some("FireDamage1"), &[0.3, 0.45])?;
    let text = raw(&state)?.text.clone();
    assert!(text.contains("Adds 6 to 13 Fire Damage to Attacks"));
    assert!(text.contains("Prefix: {range:0.3,0.45}FireDamage1"));
    assert_eq!(slots(&state)?[0], slot("FireDamage1", &[0.3, 0.45]));

    // Another slot edit keeps the rolls.
    set_rolls(&mut state, 1, Some("ColdDamage1"), &[0.5])?;
    assert!(
        raw(&state)?
            .text
            .contains("Prefix: {range:0.3,0.45}FireDamage1")
    );
    assert_eq!(slots(&state)?[0], slot("FireDamage1", &[0.3, 0.45]));

    // Saved rolls that do not give the values of the lines yield to the values.
    let game_data = state.game_data(Game::Poe2).ok_or("no game data")?;
    let mut edited = raw(&state)?.clone();
    edited.text = text.replace("Adds 6 to 13", "Adds 8 to 13");
    let edited = item_craft_state_with_data(Game::Poe2, &edited, Some(game_data)).affix_slots;
    assert_eq!(edited[0].ranges, [1.0, 0.5]);
    Ok(())
}

#[test]
fn a_patch_has_one_roll_or_a_roll_for_each_value() -> TestResult {
    let mut state = fire_ring()?;
    let before = raw(&state)?.text.clone();
    assert!(is_invalid(set_rolls(
        &mut state,
        0,
        Some("FireDamage1"),
        &[0.1, 0.2, 0.3]
    )));
    assert_eq!(raw(&state)?.text, before);
    Ok(())
}

#[test]
fn separate_rolls_need_the_game_data_of_the_line() -> TestResult {
    let mut state = fire_ring()?;
    assert!(is_invalid(set_rolls(
        &mut state,
        1,
        Some("ColdDamage1"),
        &[0.1, 0.9]
    )));
    set_rolls(&mut state, 1, Some("ColdDamage1"), &[0.1])?;
    assert!(
        raw(&state)?
            .text
            .contains("{range:0.1}Adds (5-8) to (10-16) Cold Damage to Attacks")
    );
    Ok(())
}

/// Whether the range of `line` goes from a negative to a positive value, so that a roll changes
/// its words ("(-50-30)% reduced").
fn changes_words(line: &str) -> bool {
    line.contains("(-50-30)")
}

#[test]
fn the_values_of_a_line_give_the_rolls_that_give_the_same_values() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let data = pob_fixtures::shipped_bundle(game)?;
        let lines = data.item_affixes.iter().flat_map(|affix| &affix.lines);
        let lines: BTreeSet<&String> = lines.filter(|line| roll_count(line) > 0).collect();
        let mut checked = 0;
        for line in lines.into_iter().filter(|line| !changes_words(line)) {
            let rolled = |rolls: &[f64]| {
                let rolls = Roll::Each(rolls);
                data.mod_scalability.apply_range(line, rolls, 1.0, 1.0)
            };
            for roll in [0.0, 0.13, 0.29, 0.5, 0.61, 0.77, 1.0] {
                // The game data cannot roll each line.
                let Some(text) = rolled(&[roll, 1.0 - roll].repeat(roll_count(line))) else {
                    continue;
                };
                let read: Option<Vec<f64>> = line_rolls(&text, line).into_iter().collect();
                let read = read.ok_or_else(|| format!("no rolls in {text}"))?;
                assert_eq!(rolled(&read), Some(text));
                checked += 1;
            }
        }
        assert!(checked > 1_000, "{game}: {checked}");
    }
    Ok(())
}

#[test]
fn a_line_that_starts_with_the_higher_value_gives_its_roll() {
    let line = "-(35-25) Physical Damage taken from Attacks";
    let text = "-33 Physical Damage taken from Attacks";
    assert_eq!(line_rolls(text, line), [Some(0.2)]);
}

#[test]
fn the_values_of_an_advanced_copy_give_the_rolls() {
    let line = "Adds (34-47) to (72-84) Physical Damage";
    let copy = "Adds 47(34-47) to 75(72-84) Physical Damage";
    assert_eq!(line_rolls(copy, line), [Some(1.0), Some(0.25)]);
    assert_eq!(line_rolls(line, line), [None, None]);
}
