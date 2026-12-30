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

/// The name of the shown variant of the item, and the text of its card.
fn shown_variant(test: &PageTest<'_>) -> Option<(String, String)> {
    test.page.read_with(test.cx, |page, _| {
        let EntryCard::Item(item) = &page.entry()?.card else {
            return None;
        };
        let selector = item.variants.first()?;
        let mut options = selector.options.iter();
        let option = options.find(|option| Some(option.id) == selector.selected)?;
        let lines = item.card.iter().flat_map(|card| &card.lines);
        let lines: Vec<&str> = lines.map(|line| line.text.as_str()).collect();
        Some((option.label.clone(), lines.join("; ")))
    })
}

fn variant(name: &str, line: &str) -> (String, String) {
    (name.to_owned(), line.to_owned())
}

#[gpui::test]
fn the_drop_down_shows_another_variant(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_variant", cx) else {
        return;
    };
    test.search("twin buckle");
    let summer = Some(variant("Summer", "Grants Level 20 Zap Skill"));
    let winter = Some(variant("Winter", "+30 to maximum Mana"));
    assert_eq!(shown_variant(&test), summer);
    click(test.cx, "item-variant-0");
    test.cx.simulate_keystrokes("up enter");
    settle(test.cx);
    assert_eq!(shown_variant(&test), winter);
    // The skill belongs to the other variant.
    assert!(test.cx.debug_bounds("database-skills").is_none());
    // The end of the search keeps the choice of the user.
    test.search("");
    assert_eq!(shown_variant(&test), winter);
    test.search("headh");
    assert!(test.cx.debug_bounds("item-variant-0").is_none());
    test.search("twin buckle");
    assert_eq!(shown_variant(&test), summer);
}

#[gpui::test]
fn a_search_opens_the_variant_with_the_text(cx: &mut TestAppContext) {
    let Some(mut test) = open_overview("database_variant_search", cx) else {
        return;
    };
    let winter = Some(variant("Winter", "+30 to maximum Mana"));
    test.search("30 to maximum mana");
    test.cx.simulate_keystrokes("enter");
    settle(test.cx);
    assert_eq!(shown_variant(&test), winter);
    // The next letters of a search can find another variant of the same item.
    test.search("twin buckle");
    assert_eq!(
        shown_variant(&test).map(|(name, _)| name).as_deref(),
        Some("Summer")
    );
    test.search("twin buckle mana");
    assert_eq!(shown_variant(&test), winter);
}

#[gpui::test]
fn a_foulborn_modifier_shows_beside_the_original_one(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_foulborn", cx) else {
        return;
    };
    test.search("twin buckle");
    assert!(test.cx.debug_bounds("database-original-0").is_none());
    test.search("socketed gems reservation");
    let unique = test.selected().map(|(_, key)| key);
    assert_eq!(unique.as_deref(), Some("Headhunter, Leather Belt"));
    for width in [1000., 1440.] {
        test.cx.simulate_resize(size(px(width), px(900.)));
        settle(test.cx);
        let original = test.cx.debug_bounds("database-original-0");
        let places = original.zip(test.cx.debug_bounds("database-foulborn-0"));
        assert!(places.is_some_and(|(original, foulborn)| {
            original.top() == foulborn.top() && original.right() < foulborn.left()
        }));
    }
}
