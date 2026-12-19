//! Custom, crafted, and Crucible modifier tags, as upstream "Add modifier..." and its custom
//! modifier list use them.

use pob_core::Game;

use super::affix::{load_affix_data, poe1_affixes, poe1_bases};
use super::{TestResult, apply, craft_build, raw, tag};
use crate::{ApplyAffixRequest, item_craft_state};

fn tags_of(state: &crate::BuildState) -> Result<Vec<(String, String)>, Box<dyn std::error::Error>> {
    Ok(item_craft_state(Game::Poe1, raw(state)?)
        .mods
        .into_iter()
        .map(|line| (line.tag, line.text))
        .collect())
}

#[test]
fn custom_lines_and_crafted_implicits_have_their_own_tags() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: RARE\nDoom Loop\nDiamond Ring\nImplicits: 1\n{crafted}Allocates Heavy Buffer\n\
         {crucible}+5 to Strength\n+74 to maximum Life",
    )?;
    apply(&mut state, |patch| {
        patch.add_mod = Some(tag("custom", "+20 to Dexterity"));
    })?;
    assert!(raw(&state)?.text.contains("{custom}+20 to Dexterity"));
    assert_eq!(
        tags_of(&state)?,
        [
            ("enchant", "Allocates Heavy Buffer"),
            ("crucible", "+5 to Strength"),
            ("explicit", "+74 to maximum Life"),
            ("custom", "+20 to Dexterity"),
        ]
        .map(|(tag, text)| (tag.to_owned(), text.to_owned()))
    );
    Ok(())
}

#[test]
fn a_custom_affix_takes_no_affix_slot() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: MAGIC\nHale Diamond Ring\nItem Level: 84\nImplicits: 0\n+15 to maximum Life",
    )?;
    load_affix_data(&mut state, Game::Poe1, poe1_bases(), poe1_affixes())?;
    let request = |tag: Option<&str>| ApplyAffixRequest {
        affix_id: "HybridLifeMana".to_owned(),
        tag: tag.map(str::to_owned),
    };
    // The magic ring has its one prefix.
    assert!(state.apply_item_affix(1, &request(None)).is_err());
    state.apply_item_affix(1, &request(Some("custom")))?;
    let text = &raw(&state)?.text;
    assert!(text.contains("{custom}+(20-30) to maximum Life"));
    assert!(text.contains("{custom}+(15-25) to maximum Mana"));
    Ok(())
}
