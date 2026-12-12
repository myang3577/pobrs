//! Item texts with one more affix, for the affix sort by stat and the hover compare.

use pob_core::Game;

use super::affix::{load_affix_data, poe1_affixes, poe1_bases};
use super::{TestResult, craft_build, raw};

#[test]
fn previews_each_affix_without_a_change_to_the_build() -> TestResult {
    let mut state = craft_build(Game::Poe1, "Rarity: NORMAL\nDiamond Ring\nImplicits: 0")?;
    load_affix_data(&mut state, Game::Poe1, poe1_bases(), poe1_affixes())?;
    let before = raw(&state)?.text.clone();

    let ids = ["HybridLifeMana".to_owned(), "missing".to_owned()];
    let previews = state.item_affix_previews(1, &ids)?;

    // The item is in no slot, so the first slot that it fits compares it.
    assert_eq!(previews.slot.as_deref(), Some("Ring 1"));
    let [Some(added), None] = previews.texts.as_slice() else {
        return Err(format!("unexpected previews {previews:?}").into());
    };
    assert!(added.starts_with("Rarity: RARE"));
    assert!(added.contains("to maximum Life"));
    assert_eq!(raw(&state)?.text, before);
    assert!(!state.can_undo());
    Ok(())
}
