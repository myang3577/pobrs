//! The card of a unique item.

use super::*;

#[gpui::test]
fn the_skill_of_an_item_shows_beside_its_card(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_skills", cx) else {
        return;
    };
    test.cx.simulate_resize(size(px(1440.), px(900.)));
    test.search("headh");
    assert!(test.cx.debug_bounds("database-skills").is_none());
    test.search("twin buckle");
    let places = |cx: &mut VisualTestContext| {
        let card = cx.debug_bounds("database-card");
        card.zip(cx.debug_bounds("database-skills"))
    };
    let is_beside = |(card, skills): (Bounds<Pixels>, Bounds<Pixels>)| {
        card.top() == skills.top() && card.right() < skills.left()
    };
    assert!(places(test.cx).is_some_and(is_beside));
    test.cx.simulate_resize(size(px(1000.), px(900.)));
    settle(test.cx);
    let is_below = |(card, skills): (Bounds<Pixels>, Bounds<Pixels>)| {
        card.bottom() < skills.top() && card.left() == skills.left()
    };
    assert!(places(test.cx).is_some_and(is_below));
}
