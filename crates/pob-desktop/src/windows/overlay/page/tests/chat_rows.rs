//! Tests for the rows of the chat keys. The first row of the default settings is F4, and the
//! second one is F5.

use gpui::TestAppContext;
use pob_session::settings::overlay::{ChatGames, OverlayAction, OverlaySettings};

use super::TestPage;

const EMPTY: &str = "Type a command or a message.";

#[gpui::test]
fn a_text_applies_as_the_user_types_and_an_empty_one_does_not(cx: &mut TestAppContext) {
    let mut page = TestPage::open("overlay_rows_text", cx);
    page.click("overlay-text-1");
    page.cx.simulate_keystrokes("secondary-a");
    page.cx.simulate_input("hi");
    assert_eq!(page.chat_keys()[1], ("F5".to_owned(), "hi".to_owned()));

    page.cx.simulate_keystrokes("backspace backspace");
    assert!(page.shows(EMPTY));
    assert_eq!(page.chat_keys()[1].1, "h", "the last good text stays");
    page.cx.simulate_input("ok");
    assert!(!page.shows(EMPTY));
    assert_eq!(page.chat_keys()[1].1, "ok");
}

#[gpui::test]
fn a_row_that_is_not_complete_stays_and_is_not_saved(cx: &mut TestAppContext) {
    let mut page = TestPage::open("overlay_rows_draft", cx);
    let before = page.chat_keys();
    page.click("overlay-add-key");
    // The row starts with its key.
    page.cx.simulate_keystrokes("f2");
    assert_eq!(page.chat_keys(), before);
    assert!(!page.shows(EMPTY), "the user did not write the text yet");

    page.change_elsewhere(|settings| {
        let mut keys = settings.chat_keys();
        keys.remove(0);
        assert!(settings.set_chat_keys(keys).is_ok());
    });
    assert!(!page.shows("overlay-text-0"));
    page.click("overlay-text-7");
    page.cx.simulate_input("ty");
    let saved = page.chat_keys();
    assert_eq!(saved.len(), before.len());
    assert_eq!(saved.last(), Some(&("F2".to_owned(), "ty".to_owned())));
}

#[gpui::test]
fn a_key_of_another_row_is_refused_and_the_message_names_that_row(cx: &mut TestAppContext) {
    let mut page = TestPage::open("overlay_rows_conflict", cx);
    let before = page.settings();
    page.record("overlay-key-chat-1", "f7");
    assert!(page.shows("F7 already sends /global 1. Pick another key."));
    page.record("overlay-key-chat-2", "f5");
    assert!(page.shows("F5 already sends /hideout. Pick another key."));
    assert_eq!(page.settings(), before);
}

#[gpui::test]
fn a_change_that_another_row_blocks_applies_when_the_row_goes_away(cx: &mut TestAppContext) {
    let poe1_and_poe2 = |settings: &mut OverlaySettings| {
        let mut keys = settings.chat_keys();
        keys.truncate(2);
        keys[1].key = keys[0].key;
        keys[1].games = ChatGames::Poe2;
        assert!(settings.set_chat_keys(keys).is_ok());
    };
    let mut page = TestPage::open("overlay_rows_blocked", cx);
    page.change_elsewhere(poe1_and_poe2);
    let ids = page.page.read_with(page.cx, |page, _| {
        page.rows.iter().map(|row| row.id).collect::<Vec<_>>()
    });
    assert_eq!(ids, [0, 7], "the first row stays in place");

    page.click("overlay-games-0-Both");
    assert!(page.shows("F4 already sends /hideout. Pick another key."));
    assert_eq!(page.settings().chat_keys()[0].games, ChatGames::Poe1);
    page.click("overlay-remove-7");
    assert!(!page.shows("F4 already sends /hideout. Pick another key."));
    let keys = page.settings().chat_keys();
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0].games, ChatGames::Both);
}

#[gpui::test]
fn reset_gives_all_keys_their_defaults_and_keeps_the_rest(cx: &mut TestAppContext) {
    let mut page = TestPage::open("overlay_rows_reset", cx);
    page.record("overlay-key-settings", "alt-o");
    page.record("overlay-key-wiki", "ctrl-c");
    page.click("overlay-remove-0");
    page.click("overlay-enabled");
    page.click("overlay-add-key");
    page.cx.simulate_keystrokes("f2");
    assert_eq!(page.key(OverlayAction::OpenSettings), "Alt+O");

    page.click("overlay-reset-keys");
    let mut defaults = OverlaySettings::default();
    defaults.set_enabled(false);
    assert_eq!(page.settings(), defaults);
    assert!(!page.shows("Ctrl+C is used by the game. Pick another key."));
    let rows = page.page.read_with(page.cx, |page, _| page.rows.len());
    assert_eq!(rows, 7, "the row that was not complete is gone");
}
