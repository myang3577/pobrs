//! The Modifiers part: the chances, the search, the tiers, and the method that gives the pool.

use gpui::{MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput, TestAppContext};
use pob_core::Game;
use pob_craft::item::Rarity;

use super::open_ring;
use crate::items::ItemsShell;

const PART: &str = "craft-part-modifiers";
/// "Life" has 2 tiers of the same weight as each other modifier, so it has the highest chance.
const LIFE: &str = "craft-pool-group-0";
const LIFE_TIER_1: &str = "craft-pool-tier-0-0";
const ADD_LIFE_1: &str = "craft-pool-add-0-0";

fn open_modifiers<'a>(
    label: &str,
    game: Game,
    cx: &'a mut TestAppContext,
) -> Option<ItemsShell<'a>> {
    let mut shell = open_ring(label, game, cx)?;
    shell.click(PART);
    Some(shell)
}

#[gpui::test]
fn a_tier_of_the_list_goes_to_the_item_and_its_family_is_then_taken(cx: &mut TestAppContext) {
    let Some(mut shell) = open_modifiers("craft_pool_add", Game::Poe1, cx) else {
        return;
    };
    assert!(shell.paints("craft-pool-group-6"), "each family has a row");
    assert!(!shell.paints("craft-pool-group-7"));
    assert!(!shell.paints(LIFE_TIER_1), "the tiers start closed");
    assert!(!shell.paints("craft-pool-estimate"));
    shell.click(LIFE);
    shell.click(ADD_LIFE_1);
    assert_eq!(shell.craft_mods(), ["Life2"], "tier 1 is the best one");

    // The magic item has no open prefix, so the 3 prefixes are now the last rows. "Life" is the
    // second one, and it is still open.
    assert!(!shell.paints(LIFE_TIER_1));
    assert!(shell.paints("craft-pool-tier-5-1"));
    shell.click("craft-pool-add-5-1");
    assert_eq!(shell.craft_mods(), ["Life2"], "a taken family stays out");
    shell.click("craft-pool-group-4");
    shell.click("craft-pool-add-4-0");
    assert_eq!(shell.craft_mods(), ["Life2", "Armour1"]);
    assert!(
        shell.bench(|bench| bench.item().rarity == Rarity::Rare),
        "the item gets the rarity that the second prefix needs"
    );
    shell.click("craft-remove-1");
    shell.click("craft-remove-0");
    assert!(shell.paints(LIFE_TIER_1));
    shell.click(LIFE);
    assert!(!shell.paints(LIFE_TIER_1));
}

#[gpui::test]
fn the_search_finds_a_modifier_by_its_tag(cx: &mut TestAppContext) {
    let Some(mut shell) = open_modifiers("craft_pool_search", Game::Poe1, cx) else {
        return;
    };
    shell.click("craft-pool-search");
    shell.keys("l i f e");
    assert!(shell.paints(LIFE));
    assert!(!shell.paints("craft-pool-group-1"));
    shell.keys("escape");
    assert!(shell.paints("craft-pool-group-1"));
}

#[gpui::test]
fn a_method_with_fossils_has_its_own_pool(cx: &mut TestAppContext) {
    let Some(mut shell) = open_modifiers("craft_pool_method", Game::Poe1, cx) else {
        return;
    };
    shell.click("craft-rarity-rare");
    shell.click("craft-pool-method");
    shell.click("craft-group-fossils");
    shell.click("craft-method-Frigid Fossil");
    shell.click("craft-fossils-use");
    assert!(
        !shell.paints("craft-method-search"),
        "a pick closes the dialog"
    );
    assert!(shell.paints("craft-pool-group-5"));
    assert!(!shell.paints("craft-pool-group-6"), "no life modifiers");
    assert!(shell.paints("craft-pool-estimate"));
    assert!(shell.craft_mods().is_empty(), "the item did not change");

    shell.click("craft-rarity-normal");
    assert!(
        shell.paints("craft-pool-notice"),
        "a fossil needs a rare item"
    );
    assert!(!shell.paints(LIFE));
    shell.click("craft-pool-any");
    assert!(shell.paints("craft-pool-group-6"));
}

#[gpui::test]
fn the_chances_of_poe_2_are_estimates(cx: &mut TestAppContext) {
    let Some(mut shell) = open_modifiers("craft_pool_poe2", Game::Poe2, cx) else {
        return;
    };
    assert!(shell.paints("craft-pool-estimate"));
}

#[gpui::test]
fn a_list_that_is_not_for_the_item_adds_nothing(cx: &mut TestAppContext) {
    let Some(mut shell) = open_modifiers("craft_pool_old", Game::Poe1, cx) else {
        return;
    };
    shell.click(LIFE);
    let add = shell.bounds(ADD_LIFE_1).center();
    let magic = shell.bounds("craft-rarity-magic").center();
    // The background work does not run between these clicks and the next frame.
    let mut click = |position| {
        let events = [
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                ..MouseDownEvent::default()
            }),
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                ..MouseUpEvent::default()
            }),
        ];
        for event in events {
            shell.cx.update(|window, cx| {
                window.dispatch_event(event, cx);
            });
        }
        shell.cx.update(|window, cx| {
            window.refresh();
            let _ = window.draw(cx);
        });
    };
    click(magic);
    click(add);
    assert!(shell.cx.debug_bounds("craft-pool-old").is_some());
    assert!(shell.cx.debug_bounds(LIFE_TIER_1).is_some());
    assert!(shell.craft_mods().is_empty(), "the list is of the old item");
    assert!(shell.paints("craft-pool-current"));
    shell.click(ADD_LIFE_1);
    assert_eq!(shell.craft_mods(), ["Life2"]);
}
