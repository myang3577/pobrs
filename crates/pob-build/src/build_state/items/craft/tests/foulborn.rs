//! Foulborn modifiers of unique items.

use pob_core::Game;
use serde_json::json;

use super::{TestResult, apply, craft_build, raw};
use crate::build_state::items::FoulbornPatch;
use crate::{BuildState, ItemCraftState, item_craft_state_with_data};

const ITEM: &str = "Rarity: UNIQUE\nVoll's Devotion\nAgate Amulet\nVariant: Old\nVariant: Current\n\
    Selected Variant: 2\nImplicits: 0\n+30 to maximum Life\n\
    {variant:1}60% reduced Endurance Charge Duration\n\
    {variant:2}{range:0.5}(30-40)% reduced Endurance Charge Duration\n\
    Gain an Endurance Charge\nwhen you lose it";

fn build() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = craft_build(Game::Poe1, ITEM)?;
    let mut game_data = state.game_data(Game::Poe1).cloned().ok_or("no game data")?;
    game_data.data.foulborn = serde_json::from_value(json!([
        { "unique": "Voll's Devotion",
          "original": ["(20-25)% reduced Endurance Charge Duration"],
          "mutated": ["Lose all Power Charges on reaching the maximum", "Second line"] },
        { "unique": "Voll's Devotion",
          "original": ["Gain an Endurance Charge", "when you lose it"],
          "mutated": ["One line"] },
        { "unique": "Other Amulet",
          "original": ["+30 to maximum Life"], "mutated": ["+60 to maximum Life"] },
    ]))?;
    state.load_game_data(game_data);
    Ok(state)
}

fn craft(state: &BuildState) -> Result<ItemCraftState, Box<dyn std::error::Error>> {
    let game_data = state.game_data(Game::Poe1).ok_or("no game data")?;
    Ok(item_craft_state_with_data(
        Game::Poe1,
        raw(state)?,
        Some(game_data),
    ))
}

fn active(state: &BuildState) -> Result<Vec<bool>, Box<dyn std::error::Error>> {
    Ok(craft(state)?
        .foulborn
        .iter()
        .map(|entry| entry.active)
        .collect())
}

#[test]
fn a_foulborn_modifier_replaces_the_modifier_of_the_variant_and_renames_the_item() -> TestResult {
    let mut state = build()?;
    assert_eq!(active(&state)?, [false, false]);
    let set = |state: &mut BuildState, index, active| {
        apply(state, |p| {
            p.foulborn = Some(FoulbornPatch { index, active });
        })
    };

    set(&mut state, 0, true)?;
    let text = &raw(&state)?.text;
    assert!(
        text.contains("\nFoulborn Voll's Devotion\nAgate Amulet\n"),
        "{text}"
    );
    assert!(
        text.contains(
            "{variant:2}{mutated}Lose all Power Charges on reaching the maximum\n\
             {variant:2}{mutated}Second line\n"
        ),
        "{text}"
    );
    assert!(text.contains("{variant:1}60% reduced"), "{text}");
    assert_eq!(active(&state)?, [true, false]);

    set(&mut state, 1, true)?;
    let text = &raw(&state)?.text;
    assert!(text.contains("\n{mutated}One line"), "{text}");
    assert!(!text.contains("when you lose it"), "{text}");

    set(&mut state, 0, false)?;
    set(&mut state, 1, false)?;
    let text = &raw(&state)?.text;
    assert!(text.contains("\nVoll's Devotion\nAgate Amulet\n"), "{text}");
    assert!(
        text.contains("{variant:2}(20-25)% reduced Endurance Charge Duration\n"),
        "{text}"
    );
    assert!(!text.contains("{mutated}"), "{text}");
    assert_eq!(active(&state)?, [false, false]);
    assert!(set(&mut state, 2, true).is_err());
    Ok(())
}

#[test]
fn a_rare_item_has_no_foulborn_modifiers() -> TestResult {
    let mut state = build()?;
    let rare = raw(&state)?.text.replace("Rarity: UNIQUE", "Rarity: RARE");
    state.update_item_text("Amulet", &rare)?;
    assert_eq!(craft(&state)?.foulborn, []);
    Ok(())
}

#[test]
fn foulborn_apply_and_revert_leave_an_identical_implicit_untouched() -> TestResult {
    let crit = "30% increased Global Critical Strike Chance";
    let mutated = "(25-40)% increased Effect of Consecrated Ground you create";
    let header = "Rarity: UNIQUE\nGifts from Above\nDiamond Ring\nImplicits: 1";
    let original = format!("{header}\n{crit}\n{crit}");
    let mut state = craft_build(Game::Poe1, &original)?;
    let mut game_data = state.game_data(Game::Poe1).cloned().ok_or("no game data")?;
    game_data.data.foulborn = serde_json::from_value(json!([{
        "unique": "Gifts from Above",
        "original": ["(30-35)% increased Global Critical Strike Chance"],
        "mutated": [mutated]
    }]))?;
    state.load_game_data(game_data);

    apply(&mut state, |patch| {
        patch.foulborn = Some(FoulbornPatch {
            index: 0,
            active: true,
        });
    })?;
    assert!(
        raw(&state)?
            .text
            .ends_with(&format!("Implicits: 1\n{crit}\n{{mutated}}{mutated}"))
    );
    assert_eq!(active(&state)?, [true]);

    apply(&mut state, |patch| {
        patch.foulborn = Some(FoulbornPatch {
            index: 0,
            active: false,
        });
    })?;
    assert_eq!(
        raw(&state)?.text,
        format!("{header}\n{crit}\n(30-35)% increased Global Critical Strike Chance")
    );
    assert_eq!(active(&state)?, [false]);
    Ok(())
}
