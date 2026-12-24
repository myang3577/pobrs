//! The import box tells while the user types if the text is valid, and imports with Enter.

use gpui::TestAppContext;

use super::{POE1_XML, code_state, enter_code, notice, open_import, press_enter};
use crate::support::app::new_fixture;
use pob_desktop::home::builds::import::ImportPanel;

#[gpui::test]
fn tells_while_the_user_types_if_the_text_is_valid(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_box_valid") else {
        return;
    };
    let (_, _, tab, cx) = open_import(&fixture, cx);
    assert_eq!(code_state(&tab, cx), (String::new(), false));

    enter_code(&tab, "https://pobb.in/abc123", cx);
    assert_eq!(
        code_state(&tab, cx),
        ("URL is valid (pobb.in)".to_owned(), true)
    );

    enter_code(&tab, POE1_XML, cx);
    assert_eq!(code_state(&tab, cx), ("XML is valid".to_owned(), true));
}

#[gpui::test]
fn does_not_import_text_that_is_not_a_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_box_invalid") else {
        return;
    };
    let (_, _, tab, cx) = open_import(&fixture, cx);
    enter_code(&tab, "x", cx);
    assert_eq!(code_state(&tab, cx), ("Invalid input".to_owned(), false));
    press_enter(&tab, cx);
    assert!(tab.read_with(cx, |tab, _| tab.build_preview().is_none()));
    enter_code(&tab, "https://example.com/abc", cx);
    assert!(!code_state(&tab, cx).1);
}

#[gpui::test]
fn typing_checks_the_text_and_enter_imports(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_box_enter") else {
        return;
    };
    let (_, session, tab, cx) = open_import(&fixture, cx);
    let handle = tab.read_with(cx, ImportPanel::field_focus);
    cx.update(|window, cx| window.focus(&handle, cx));
    cx.simulate_input(POE1_XML);
    cx.run_until_parked();
    assert_eq!(code_state(&tab, cx), ("XML is valid".to_owned(), true));

    press_enter(&tab, cx);
    assert!(notice(cx).starts_with("Imported PoE 1"), "{}", notice(cx));
    let level = session.read_with(cx, |session, _| session.build().map(|b| b.level));
    assert_eq!(level, Some(90));
}
