use gpui::{TestAppContext, px};
use pob_core::build_xml::PartyBox;

use super::PartyTest;
use crate::TabId;

#[gpui::test]
fn advanced_editors_grow_again_after_returning_to_the_tab(cx: &mut TestAppContext) {
    let Some(mut test) = PartyTest::open("party_reopen_advanced", cx) else {
        return;
    };
    test.click("party-advanced");
    test.click("Warcry Skills");
    test.app
        .update(test.cx, |app, cx| app.select_tab(TabId::Notes, cx));
    assert_eq!(
        test.app.read_with(test.cx, |app, _| app.active_tab()),
        Some(TabId::Notes)
    );
    test.app
        .update(test.cx, |app, cx| app.select_tab(TabId::Party, cx));
    assert_eq!(
        test.app.read_with(test.cx, |app, _| app.active_tab()),
        Some(TabId::Party)
    );
    assert!(
        test.bounds("Aura")
            .is_some_and(|bounds| bounds.size.height > px(106.))
    );
}

#[gpui::test]
fn the_boxes_are_in_two_columns_and_focus_grows_the_editor(cx: &mut TestAppContext) {
    let Some(mut test) = PartyTest::open("party_layout", cx) else {
        return;
    };
    let left = [
        "party-heading-Aura",
        "party-heading-Warcry Skills",
        "party-heading-Link Skills",
    ];
    let right = [
        "party-heading-PartyMemberStats",
        "party-heading-EnemyConditions",
        "party-heading-EnemyMods",
        "party-heading-Curse",
    ];
    let left: Vec<_> = left.into_iter().filter_map(|id| test.bounds(id)).collect();
    let right: Vec<_> = right.into_iter().filter_map(|id| test.bounds(id)).collect();
    assert_eq!(left.len(), 3);
    assert_eq!(right.len(), 4);
    for column in [&left, &right] {
        assert!(column.windows(2).all(|pair| {
            pair[0].origin.x == pair[1].origin.x && pair[0].origin.y < pair[1].origin.y
        }));
    }
    assert!(
        left.first()
            .zip(right.first())
            .is_some_and(|(left, right)| left.origin.x < right.origin.x)
    );

    test.click("party-advanced");
    let height = |test: &mut PartyTest<'_>, id| test.bounds(id).map(|bounds| bounds.size.height);
    assert!(height(&mut test, "Aura").is_some_and(|height| height > px(106.)));
    assert_eq!(height(&mut test, "Warcry Skills"), Some(px(106.)));
    let curse_height = height(&mut test, "Curse");
    assert!(curse_height.is_some_and(|height| height > px(106.)));
    test.click("Warcry Skills");
    assert_eq!(height(&mut test, "Aura"), Some(px(106.)));
    assert!(height(&mut test, "Warcry Skills").is_some_and(|height| height > px(106.)));
    assert_eq!(height(&mut test, "Curse"), curse_height);
}

#[gpui::test]
fn a_multiline_edit_applies_on_blur(cx: &mut TestAppContext) {
    let Some(mut test) = PartyTest::open("party_edit", cx) else {
        return;
    };
    test.click("party-advanced");
    test.click("Aura");
    test.paste("Haste\n100");
    assert_eq!(test.text(PartyBox::Aura), "");
    test.click("Warcry Skills");
    assert_eq!(test.text(PartyBox::Aura), "Haste\n100");
}

#[gpui::test]
fn clicking_clear_commits_the_blurred_draft_before_clearing_it(cx: &mut TestAppContext) {
    let Some(mut test) = PartyTest::open("party_clear_draft", cx) else {
        return;
    };
    test.click("party-advanced");
    test.click("Aura");
    test.paste("Haste\n100");
    test.click("party-clear");
    assert_eq!(test.text(PartyBox::Aura), "");
}
