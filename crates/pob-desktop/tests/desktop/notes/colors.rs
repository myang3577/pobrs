//! Color buttons, hidden color codes, and the undo history of the notes editor.

use gpui::{Hsla, TestAppContext, rgb};

use super::{Notes, open_notes};
use crate::support::app::new_fixture;
use pob_desktop::tabs::notes::{NotesView, ToggleColorCodes, ToggleReadView};

const FIRE: &str = "^xB97123";

/// Types "a fire b" and colors "fire" with the Fire button.
fn color_fire(notes: &mut Notes<'_>) {
    notes.type_text("a fire b");
    let (area, tab) = (notes.area.clone(), notes.tab.clone());
    area.update_in(notes.cx, |area, window, cx| {
        area.set_selection(2..6, window, cx);
    });
    tab.update_in(notes.cx, |tab, window, cx| {
        tab.color_selection(FIRE, window, cx);
    });
    notes.cx.run_until_parked();
    assert_eq!(notes.saved(), "a ^xB97123fire^7 b");
}

fn toggle_codes(notes: &mut Notes<'_>) {
    let tab = notes.tab.clone();
    tab.update_in(notes.cx, |tab, window, cx| {
        tab.toggle_codes(&ToggleColorCodes, window, cx);
    });
}

#[gpui::test]
fn a_button_colors_the_selected_text(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("notes_color_button") else {
        return;
    };
    let mut notes = open_notes(&fixture, cx);
    color_fire(&mut notes);
    assert_eq!(notes.shown(), "a fire b");
    let (area, tab) = (notes.area.clone(), notes.tab.clone());
    assert_eq!(area.read_with(notes.cx, |area, _| area.selection()), 6..6);

    area.update_in(notes.cx, |area, window, cx| {
        area.set_selection(0..0, window, cx);
    });
    tab.update_in(notes.cx, |tab, window, cx| {
        tab.color_selection("^7", window, cx);
    });
    notes.cx.run_until_parked();
    assert_eq!(notes.saved(), "^7a ^xB97123fire^7 b");
}

#[gpui::test]
fn codes_are_hidden_at_first_and_show_on_request(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("notes_hidden_codes") else {
        return;
    };
    let mut notes = open_notes(&fixture, cx);
    notes.type_text("a ^xB97123fire");
    assert_eq!(notes.shown(), "a fire");
    toggle_codes(&mut notes);
    assert_eq!(notes.shown(), "a ^xB97123fire");
    let faded = notes.area.read_with(notes.cx, |area, _| {
        area.spans()
            .iter()
            .any(|span| span.range == (2..10) && (span.color.a - 0.55).abs() < 0.01)
    });
    assert!(faded, "a shown code is faded");
    toggle_codes(&mut notes);
    assert_eq!(notes.shown(), "a fire");
}

#[gpui::test]
fn the_read_view_shows_the_colored_text_and_takes_no_edits(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("notes_read_view") else {
        return;
    };
    let mut notes = open_notes(&fixture, cx);
    notes.type_text("a ^xB97123fire");
    toggle_codes(&mut notes);
    notes.cx.dispatch_action(ToggleReadView);
    let view = |notes: &mut Notes<'_>| notes.tab.read_with(notes.cx, |tab, _| tab.view());
    assert_eq!(view(&mut notes), NotesView::Read);
    assert_eq!(notes.shown(), "a fire");

    notes.cx.simulate_input("!");
    notes.cx.simulate_keystrokes("backspace secondary-z");
    notes.cx.run_until_parked();
    assert_eq!(notes.saved(), "a ^xB97123fire");

    notes.click("notes-edit");
    assert_eq!(view(&mut notes), NotesView::Edit);
    assert_eq!(notes.shown(), "a ^xB97123fire", "the codes show again");
    notes.click("notes-read");
    assert_eq!(view(&mut notes), NotesView::Read);
}

#[gpui::test]
fn edits_without_the_codes_keep_them(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("notes_keep_codes") else {
        return;
    };
    let mut notes = open_notes(&fixture, cx);
    notes.type_text("a ^xB97123fire");
    notes.cx.simulate_input("!");
    notes.cx.run_until_parked();
    assert_eq!(notes.saved(), "a ^xB97123fire!");
    let fire: Hsla = rgb(0xb9_71_23).into();
    let colored = notes.area.read_with(notes.cx, |area, _| {
        area.spans()
            .iter()
            .any(|span| span.range == (2..7) && span.color == fire)
    });
    assert!(colored, "the new text has the color of the code before it");
}

#[gpui::test]
fn undo_and_redo_restore_each_change_also_a_color(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("notes_history") else {
        return;
    };
    let mut notes = open_notes(&fixture, cx);
    let original = notes.saved();
    color_fire(&mut notes);

    notes.cx.simulate_keystrokes("secondary-z");
    notes.cx.run_until_parked();
    assert_eq!(notes.saved(), "a fire b");
    notes.cx.simulate_keystrokes("secondary-shift-z");
    notes.cx.run_until_parked();
    assert_eq!(notes.saved(), "a ^xB97123fire^7 b");
    notes.cx.simulate_keystrokes("secondary-z secondary-z");
    notes.cx.run_until_parked();
    assert_eq!(notes.saved(), original);
    assert_eq!(notes.shown(), original);
}
