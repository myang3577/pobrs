//! The item header: the rarity, the influences, and the modifiers.

use gpui::TestAppContext;
use pob_core::Game;
use pob_craft::item::Rarity;

use super::{open_full_ring, open_ring};

#[gpui::test]
fn the_header_adds_locks_and_removes_a_modifier(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_header_mods", Game::Poe1, cx) else {
        return;
    };
    assert!(!shell.paints("craft-mod-0"));
    shell.click("craft-rarity-rare");
    assert!(shell.bench(|bench| bench.item().rarity == Rarity::Rare));
    shell.click("craft-add-mod");
    shell.keys("l i f e enter");
    shell.click("craft-mod-tier-0");
    assert_eq!(shell.craft_mods(), ["Life2"], "the best tier comes first");
    shell.click("craft-fracture-0");
    assert!(shell.bench(|bench| bench.mods()[0].fractured));

    shell.click("craft-method-Orb of Annulment");
    assert_eq!(shell.craft_mods(), ["Life2"], "a fractured modifier stays");
    shell.click("craft-fracture-0");
    shell.click("craft-remove-0");
    assert_eq!(shell.craft_mods(), Vec::<String>::new());
}

#[gpui::test]
fn only_poe_1_items_have_influences(cx: &mut TestAppContext) {
    let Some(mut shell) = open_ring("craft_header_influences", Game::Poe2, cx) else {
        return;
    };
    assert!(shell.paints("craft-rarity-magic"));
    assert!(!shell.paints("craft-influence-shaper"));
}

#[gpui::test]
fn an_item_with_too_many_modifiers_shows_its_limit_and_a_warning(cx: &mut TestAppContext) {
    let Some(mut shell) = open_full_ring("craft_header_over_limit", cx) else {
        return;
    };
    assert_eq!(shell.craft_mods().len(), 5);
    assert!(shell.paints("craft-side-suffix-4-of-3"));
    assert!(shell.paints("craft-side-prefix-1-of-3"));
    assert!(shell.paints("craft-over-limit"));
    shell.click("craft-remove-4");
    assert!(shell.paints("craft-side-suffix-3-of-3"));
    assert!(!shell.paints("craft-over-limit"));
}
