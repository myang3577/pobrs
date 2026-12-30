//! Tests for the odds of the modifiers of a type of item.

use gpui::{TestAppContext, px, size};

use super::super::details::DetailsState;
use super::super::tests::{PageTest, open_overview};
use super::odds::chance_text;
use crate::atlas::tests::{click, settle};

#[test]
fn a_small_chance_keeps_its_digits() {
    assert_eq!(chance_text(0.1131), "11.3%");
    assert_eq!(chance_text(0.0377), "3.77%");
    assert_eq!(chance_text(0.0001), "<0.1%");
    assert_eq!(chance_text(0.), "0%");
    assert_eq!(chance_text(1.), "100.0%");
}

/// The weight of the wanted modifiers and of the pool.
fn odds(test: &PageTest<'_>) -> Option<(u32, u32)> {
    test.page
        .read_with(test.cx, |page, _| match &page.details.state {
            DetailsState::Ready(view) => {
                let odds = view.odds.as_ref()?.choices.odds(&view.sections);
                Some((odds.wanted, odds.total))
            }
            DetailsState::Empty | DetailsState::Failed(_) => None,
        })
}

#[gpui::test]
fn the_player_wants_and_blocks_modifiers(cx: &mut TestAppContext) {
    let Some(test) = open_overview("database_odds", cx) else {
        return;
    };
    test.cx.simulate_resize(size(px(1440.), px(900.)));
    settle(test.cx);
    click(test.cx, "database-filter-Modifiers-Belt");
    // The belt has two tiers of life and one of strength.
    assert_eq!(odds(&test), Some((0, 3000)));
    assert!(test.cx.debug_bounds("database-odds-chance").is_none());
    click(test.cx, "database-want-0-0");
    assert_eq!(odds(&test), Some((2000, 3000)));
    assert!(test.cx.debug_bounds("database-odds-chance").is_some());
    click(test.cx, "database-block-0-1");
    assert_eq!(odds(&test), Some((2000, 2000)));
    click(test.cx, "database-block-0-1");
    // A click on the best tier wants only this tier.
    click(test.cx, "database-affix-0-0");
    click(test.cx, "database-tier-0-0-0");
    assert_eq!(odds(&test), Some((1000, 3000)));
    // Another click on the check mark stops wanting the modifier.
    click(test.cx, "database-want-0-0");
    assert_eq!(odds(&test), Some((0, 3000)));
}

#[gpui::test]
fn a_type_of_modifier_closes(cx: &mut TestAppContext) {
    let Some(test) = open_overview("database_odds_close", cx) else {
        return;
    };
    click(test.cx, "database-filter-Modifiers-Belt");
    assert!(test.cx.debug_bounds("database-affix-0-0").is_some());
    click(test.cx, "database-section-0");
    assert!(test.cx.debug_bounds("database-affix-0-0").is_none());
}
