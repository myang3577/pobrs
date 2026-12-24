//! The character popover of the header: it opens from the build name, closes on Escape and on a
//! click outside it, and has the level, whose field steps with the arrow keys and the wheel.

use gpui::{Modifiers, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, px};

use crate::shell::{click, level_and_history, open_shell, write_both_games};
use crate::support::app::new_fixture;
use crate::support::keys::press;

fn is_open(visual: &mut VisualTestContext) -> bool {
    let _ = visual.refresh();
    visual.debug_bounds("header-character").is_some()
}

#[gpui::test]
fn the_character_popover_opens_and_closes(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("header_character") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_, _, visual) = open_shell(&fixture, data_dir, cx);
    assert!(!is_open(visual));

    click(visual, "header-build-name");
    assert!(is_open(visual));
    for control in [
        "header-class",
        "header-ascendancy",
        "header-bloodline",
        "header-level-field",
        "point-summary",
        "header-loadouts",
        "header-save-as",
    ] {
        assert!(visual.debug_bounds(control).is_some(), "{control} shows");
    }
    press(visual, "escape");
    assert!(!is_open(visual));

    click(visual, "header-build-name");
    visual.simulate_click(point(px(1000.), px(700.)), Modifiers::default());
    visual.run_until_parked();
    assert!(!is_open(visual));

    // PoE 2 has no bloodlines.
    click(visual, "rail-game-poe2");
    click(visual, "header-build-name");
    assert!(is_open(visual));
    assert!(visual.debug_bounds("header-bloodline").is_none());
}

/// A click in the list of a select, which can cover the page outside the popover, keeps the
/// popover open.
#[gpui::test]
fn the_lists_of_the_character_popover_keep_it_open(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("header_character_lists") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_, _, visual) = open_shell(&fixture, data_dir, cx);
    click(visual, "header-build-name");
    click(visual, "header-ascendancy");
    press(visual, "enter");
    assert!(is_open(visual));
}

#[gpui::test]
fn level_field_steps_with_arrows_and_wheel_without_step_buttons(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("header_level_wheel") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_, session, visual) = open_shell(&fixture, data_dir, cx);
    click(visual, "header-build-name");
    assert!(is_open(visual));
    for button in ["increase", "decrease"] {
        assert!(visual.debug_bounds(button).is_none(), "no step button");
    }

    // The mouse wheel steps the level without a click to focus first.
    let center = visual
        .debug_bounds("header-level-field")
        .unwrap_or_default()
        .center();
    visual.simulate_event(ScrollEvent {
        position: center,
        delta: ScrollDelta::Lines(point(0., 1.)),
        ..ScrollEvent::default()
    });
    visual.run_until_parked();
    assert_eq!(level_and_history(&session, visual).0, 2);

    click(visual, "header-level-field");
    press(visual, "up");
    assert_eq!(level_and_history(&session, visual).0, 3);
    press(visual, "down");
    assert_eq!(level_and_history(&session, visual).0, 2);
}

/// Tab goes to the first control of the open popover, and Escape gives the focus back.
#[gpui::test]
fn the_character_popover_takes_and_returns_the_focus(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("header_character_focus") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);
    let popover = app.read_with(visual, |app, _| app.header().clone());
    click(visual, "header-build-name");
    let before = visual.update(|window, cx| window.focused(cx));
    press(visual, "tab");
    let first = visual.update(|window, cx| window.focused(cx));
    assert_ne!(first, before, "Tab moves into the popover");
    press(visual, "enter");
    assert!(is_open(visual), "Enter opens the list of the first control");
    press(visual, "escape");
    press(visual, "escape");
    assert!(!is_open(visual));
    assert!(!popover.read_with(visual, |header, _| header.is_character_open()));
}

/// A dialog and another page close the popover, which would draw over them.
#[gpui::test]
fn dialogs_and_pages_close_the_character_popover(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("header_character_dialog") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);
    click(visual, "header-build-name");
    app.update(visual, pob_desktop::DesktopApp::open_manage_loadouts);
    visual.run_until_parked();
    assert!(!is_open(visual), "a dialog closes the popover");
    app.update(visual, pob_desktop::DesktopApp::close_shell_dialog);
    visual.run_until_parked();

    click(visual, "header-build-name");
    assert!(is_open(visual));
    press(visual, "secondary-4");
    assert!(!is_open(visual), "another page closes the popover");
}
