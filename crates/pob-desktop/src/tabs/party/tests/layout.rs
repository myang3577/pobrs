use gpui::{TestAppContext, px, size};
use pob_core::build_xml::PartyBox;

use super::super::{RebuildPartyEffects, TogglePartyDetails, TurnOffPartyEffects};
use super::PartyTest;

const PANELS: [&str; 7] = [
    "party-panel-Aura",
    "party-panel-Warcry Skills",
    "party-panel-Link Skills",
    "party-panel-Curse",
    "party-panel-EnemyConditions",
    "party-panel-EnemyMods",
    "party-panel-PartyMemberStats",
];

#[gpui::test]
fn the_panels_are_in_two_columns_and_in_one_on_a_narrow_page(cx: &mut TestAppContext) {
    let Some(mut test) = PartyTest::open("party_layout", cx) else {
        return;
    };
    let lefts = |test: &mut PartyTest<'_>| -> Vec<_> {
        PANELS
            .into_iter()
            .filter_map(|id| test.bounds(id))
            .map(|bounds| bounds.left())
            .collect()
    };
    let wide = lefts(&mut test);
    assert!(wide[..3].iter().all(|&left| left == wide[0]));
    assert!(wide[3..].iter().all(|&left| left == wide[3]));
    assert!(wide[0] < wide[3]);

    test.cx.simulate_resize(size(px(900.), px(900.)));
    test.cx.run_until_parked();
    let narrow = lefts(&mut test);
    assert!(narrow.iter().all(|&left| left == narrow[0]));
    let right = test.bounds(PANELS[0]).map(|bounds| bounds.right());
    assert!(right.is_some_and(|right| right <= px(900.)));
}

#[gpui::test]
fn an_editor_grows_with_its_text(cx: &mut TestAppContext) {
    let Some(mut test) = PartyTest::open("party_editor_height", cx) else {
        return;
    };
    test.click("party-advanced");
    let height = |test: &mut PartyTest<'_>, id| test.bounds(id).map(|bounds| bounds.size.height);
    let empty = height(&mut test, "Aura");
    assert_eq!(height(&mut test, "Warcry Skills"), empty);
    test.click("Aura");
    test.paste(&"Haste\n".repeat(8));
    assert!(height(&mut test, "Aura") > empty);
    assert_eq!(height(&mut test, "Warcry Skills"), empty);
}

#[gpui::test]
fn the_commands_work_without_the_focus_in_the_page(cx: &mut TestAppContext) {
    let Some(mut test) = PartyTest::open("party_commands", cx) else {
        return;
    };
    test.cx.dispatch_action(TogglePartyDetails);
    assert_eq!(
        test.view().map(|party| party.show_advanced_tools),
        Some(true)
    );
    test.cx.dispatch_action(TurnOffPartyEffects);
    assert_eq!(test.view().map(|party| party.effects_enabled), Some(false));
    test.cx.dispatch_action(RebuildPartyEffects);
    assert_eq!(test.view().map(|party| party.effects_enabled), Some(true));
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
