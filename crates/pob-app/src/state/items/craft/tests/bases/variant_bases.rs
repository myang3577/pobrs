//! Unique items whose variants have different bases.

use pob_core::Game;
use serde_json::{Value, json};

use super::super::affix::load_affix_data;
use super::super::{TestResult, apply, craft_build, raw};
use crate::{AppState, ItemCraftState, item_craft_state_with_data};

const BASES: &str = "{variant:1}Coral Amulet\n{variant:2,3}Marble Amulet\n";
const VARIANTS: &str = "Variant: Pre 3.0.0\nVariant: Pre 3.12.0\nVariant: Current\n";

fn amulet(name: &str) -> Value {
    json!({"name": name, "item_type": "Amulet", "tags": ["amulet", "default"],
        "implicit_mod_types": [], "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
        "hidden": false, "granted_skills_have_no_reservation": false})
}

fn bloodgrip(game: Game, body: &str) -> Result<AppState, Box<dyn std::error::Error>> {
    let text = format!("Rarity: UNIQUE\nBloodgrip\nMarble Amulet\n{body}");
    let mut state = craft_build(game, &text)?;
    let bases = json!([amulet("Coral Amulet"), amulet("Marble Amulet")]);
    load_affix_data(&mut state, game, bases, json!([]))?;
    Ok(state)
}

fn craft_state(state: &AppState, game: Game) -> Result<ItemCraftState, Box<dyn std::error::Error>> {
    let data = &state.bundle(game).ok_or("missing bundle")?.data;
    Ok(item_craft_state_with_data(game, raw(state)?, Some(data)))
}

#[test]
fn the_selected_variant_sets_the_base_in_each_text_order() -> TestResult {
    let modifiers = "Implicits: 0\n+60 to maximum Life";
    for game in [Game::Poe1, Game::Poe2] {
        for (variant, expected) in [
            (1, "Coral Amulet"),
            (2, "Marble Amulet"),
            (3, "Marble Amulet"),
        ] {
            let selected = format!("Selected Variant: {variant}\n");
            for body in [
                // The unique browser.
                format!("{BASES}{VARIANTS}{selected}{modifiers}"),
                // The text that upstream saves.
                format!("{VARIANTS}{selected}{BASES}{modifiers}"),
            ] {
                let mut state = bloodgrip(game, &body)?;
                for edit in ["as imported", "corrupted"] {
                    let craft = craft_state(&state, game)?;
                    assert_eq!(craft.base_name, expected, "{game:?} {edit} {body}");
                    assert_eq!(craft.base_lines.join("\n"), BASES.trim_end(), "{body}");
                    apply(&mut state, |patch| patch.corrupted = Some(true))?;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn an_item_with_one_base_has_no_base_lines() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let state = bloodgrip(game, "Implicits: 0\n{variant:1}+60 to maximum Life")?;
        let craft = craft_state(&state, game)?;
        assert_eq!(craft.base_name, "Marble Amulet");
        assert_eq!(craft.base_lines, [""; 0]);
    }
    Ok(())
}

#[test]
fn the_unique_browser_gets_the_base_lines() -> TestResult {
    let mut state = bloodgrip(Game::Poe1, "Implicits: 0")?;
    let mut bundle = state.bundle(Game::Poe1).cloned().ok_or("missing bundle")?;
    let text = format!("Rarity: UNIQUE\nBloodgrip\nMarble Amulet\n{BASES}{VARIANTS}Implicits: 0");
    bundle.data.uniques = serde_json::from_value(json!([
        {"name": "Bloodgrip", "base_name": "Marble Amulet", "item_type": "Amulet", "raw": text,
         "league": null, "source": null, "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0}
    ]))?;
    state.load_bundle(bundle);
    let uniques = state.list_uniques(Game::Poe1);
    assert_eq!(uniques[0].base_lines.join("\n"), BASES.trim_end());
    Ok(())
}
