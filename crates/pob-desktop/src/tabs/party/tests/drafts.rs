use gpui::{Focusable, TestAppContext};
use pob_build::{BUILD_EXTENSION, DocumentStore};
use pob_core::build_xml::{BuildDocument, PartyBox};

use super::PartyTest;

const BUILD_NAME: &str = "Party";
const DRAFT: &str = "Haste\n100";

fn open_with_draft<'a>(name: &str, cx: &'a mut TestAppContext) -> Option<PartyTest<'a>> {
    let mut test = PartyTest::open(name, cx)?;
    test.click("party-advanced");
    assert!(
        test.session
            .read_with(test.cx, |session, _| session
                .build_session()
                .save_build(BUILD_NAME))
            .is_ok()
    );
    test.session
        .update(test.cx, crate::SessionController::refresh);
    test.cx.run_until_parked();
    test.click("Aura");
    test.paste(DRAFT);
    assert_eq!(test.text(PartyBox::Aura), "");
    assert!(
        !test
            .session
            .read_with(test.cx, |session, _| session.is_dirty())
    );
    Some(test)
}

#[gpui::test]
fn close_build_shortcut_prompts_for_a_focused_party_draft(cx: &mut TestAppContext) {
    let Some(mut test) = open_with_draft("party_draft_close_build", cx) else {
        return;
    };
    test.cx.simulate_keystrokes("ctrl-w");
    assert!(
        test.app
            .read_with(test.cx, |app, _| app.is_unsaved_prompt_open())
    );
    assert_eq!(test.text(PartyBox::Aura), DRAFT);
}

#[gpui::test]
fn native_window_close_prompts_for_a_focused_party_draft(cx: &mut TestAppContext) {
    let Some(mut test) = open_with_draft("party_draft_close_window", cx) else {
        return;
    };
    assert!(!test.cx.simulate_close());
    assert!(
        test.app
            .read_with(test.cx, |app, _| app.is_unsaved_prompt_open())
    );
    test.cx.run_until_parked();
    assert_eq!(test.text(PartyBox::Aura), DRAFT);
}

#[gpui::test]
fn save_shortcut_writes_the_focused_party_draft_and_keeps_focus(cx: &mut TestAppContext) {
    let Some(test) = open_with_draft("party_draft_save", cx) else {
        return;
    };
    test.cx.simulate_keystrokes("secondary-s");
    let saved = DocumentStore::new(test.fixture.root().join("builds"), BUILD_EXTENSION)
        .load(BUILD_NAME)
        .ok()
        .and_then(|xml| BuildDocument::parse(&xml).ok())
        .map(|doc| doc.party.text(PartyBox::Aura).to_owned());
    assert_eq!(saved.as_deref(), Some(DRAFT));
    assert!(
        !test
            .session
            .read_with(test.cx, |session, _| session.is_dirty())
    );
    assert!(test.cx.update(|window, cx| {
        test.tab
            .read(cx)
            .editors
            .area(PartyBox::Aura)
            .is_some_and(|area| area.read(cx).focus_handle(cx).is_focused(window))
    }));
    assert_eq!(
        test.tab.read_with(test.cx, |tab, _| tab.focused),
        Some(PartyBox::Aura)
    );
}
