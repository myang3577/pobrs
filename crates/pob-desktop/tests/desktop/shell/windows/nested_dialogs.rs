//! Ctrl/Cmd+N after nested dialogs and prompts: the unsaved-changes prompt that `Saved builds`
//! opens, `Saved builds` that the prompt opens, the inline Delete prompt of `Saved builds`, and its
//! search field that gives up the focus. The focus stays in the open dialog, or goes back to the
//! shell, so that the key acts at once.

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, Window, point, px};
use pob_build::SavedKind;
use pob_core::Game;
use pob_desktop::dialogs::builds::rules::SelectedRow;
use pob_desktop::{DesktopApp, StartupBuild};
use pob_fixtures::DesktopFixture;

use crate::support::app::{init_app, new_fixture, offline, open_app_window, write_both_games};
use crate::support::keys::press;

/// A window with a new build that has unsaved changes, and the fixture of its data.
fn open_dirty_window<'a>(
    label: &str,
    cx: &'a mut TestAppContext,
) -> Option<(
    DesktopFixture,
    Entity<DesktopApp>,
    &'a mut VisualTestContext,
)> {
    let fixture = new_fixture(label)?;
    let _ = init_app(&fixture, write_both_games(&fixture), offline(), cx);
    let (app, session, visual) = open_app_window(Game::Poe1, StartupBuild::New, cx);
    session.update(visual, |session, cx| {
        session.run_edit(|session| session.update_notes("Unsaved".to_owned()), cx);
    });
    visual.run_until_parked();
    Some((fixture, app, visual))
}

/// Runs the next-frame callbacks until none are left, as the frame loop of the platform does.
fn next_frame(visual: &mut VisualTestContext) {
    while visual.update(Window::simulate_next_frame) > 0 {
        visual.run_until_parked();
    }
}

fn keys(visual: &mut VisualTestContext, keys: &str) {
    visual.simulate_keystrokes(keys);
    visual.run_until_parked();
    next_frame(visual);
}

fn click(visual: &mut VisualTestContext, selector: &'static str) {
    let bounds = visual.debug_bounds(selector);
    assert!(bounds.is_some(), "{selector} shows");
    visual.simulate_click(bounds.unwrap_or_default().center(), Modifiers::default());
    visual.run_until_parked();
    next_frame(visual);
}

fn window_count(visual: &mut VisualTestContext) -> usize {
    visual.update(|_, cx| cx.windows().len())
}

fn builds_open(app: &Entity<DesktopApp>, visual: &VisualTestContext) -> bool {
    app.read_with(visual, |app, _| app.is_builds_open())
}

fn prompt_open(app: &Entity<DesktopApp>, visual: &VisualTestContext) -> bool {
    app.read_with(visual, |app, _| app.is_unsaved_prompt_open())
}

fn open_saved_builds(app: &Entity<DesktopApp>, visual: &mut VisualTestContext) {
    app.update_in(visual, |app, window, cx| {
        app.open_builds_dialog(None, window, cx);
    });
    visual.run_until_parked();
    next_frame(visual);
    assert!(builds_open(app, visual));
}

/// Asserts that Ctrl/Cmd+N opens one window, and makes the first window active again.
fn assert_new_window_key_opens_a_window(visual: &mut VisualTestContext, case: &str) {
    let windows = window_count(visual);
    keys(visual, "secondary-n");
    assert_eq!(window_count(visual), windows + 1, "{case}: a window opens");
    visual.update(|window, _| window.activate_window());
    visual.run_until_parked();
}

#[gpui::test]
fn new_window_key_works_after_the_prompt_that_saved_builds_opened(cx: &mut TestAppContext) {
    let Some((_fixture, app, visual)) = open_dirty_window("nested_prompt_new_window", cx) else {
        return;
    };
    for close in ["escape", "unsaved-cancel"] {
        open_saved_builds(&app, visual);
        let search = visual.debug_bounds("builds-search");
        assert!(search.is_some(), "the search field of Saved builds shows");
        // A mouse down focuses the field without a click.
        visual.simulate_mouse_down(
            search.unwrap_or_default().center(),
            MouseButton::Left,
            Modifiers::default(),
        );
        // New build in Saved builds asks about the unsaved changes.
        keys(visual, "secondary-n");
        assert!(!builds_open(&app, visual));
        assert!(prompt_open(&app, visual));
        if close == "escape" {
            press(visual, "escape");
            next_frame(visual);
        } else {
            click(visual, close);
        }
        assert!(!prompt_open(&app, visual), "{close} closes the prompt");
        assert_new_window_key_opens_a_window(visual, close);
    }
}

#[gpui::test]
fn new_window_key_works_after_saved_builds_that_the_prompt_opened(cx: &mut TestAppContext) {
    let Some((_fixture, app, visual)) = open_dirty_window("nested_naming_new_window", cx) else {
        return;
    };
    for close in ["escape", "saved-builds-modal-close"] {
        app.update(visual, DesktopApp::request_new_build);
        visual.run_until_parked();
        next_frame(visual);
        // Save of an unnamed build opens Saved builds to name it.
        click(visual, "unsaved-save");
        assert!(builds_open(&app, visual));
        if close == "escape" {
            press(visual, "escape");
            next_frame(visual);
        } else {
            click(visual, close);
        }
        assert!(!builds_open(&app, visual), "{close} closes Saved builds");
        assert_new_window_key_opens_a_window(visual, close);
    }
}

#[gpui::test]
fn saved_builds_keeps_the_focus_after_its_delete_prompt(cx: &mut TestAppContext) {
    let Some((_fixture, app, visual)) = open_dirty_window("nested_delete_prompt", cx) else {
        return;
    };
    let session = app.read_with(visual, |app, _| app.session().clone());
    session.update(visual, |session, cx| {
        session.save_build("Doomed".to_owned(), |_, _| {}, cx);
    });
    visual.run_until_parked();
    open_saved_builds(&app, visual);
    let modal = app.read_with(visual, |app, _| app.builds_modal());
    let Some(modal) = modal else {
        return;
    };
    modal.update_in(visual, |modal, window, cx| {
        let row = SelectedRow {
            kind: SavedKind::Build,
            path: "Doomed".to_owned(),
        };
        modal.start_row_action(row, "delete", window, cx);
    });
    visual.run_until_parked();
    next_frame(visual);
    click(visual, "builds-delete-confirm");
    assert!(builds_open(&app, visual), "Saved builds stays open");

    // The key is New build of Saved builds, which asks about the build that has no file now.
    let windows = window_count(visual);
    keys(visual, "secondary-n");
    assert_eq!(window_count(visual), windows, "no window opens");
    assert!(!builds_open(&app, visual));
    assert!(prompt_open(&app, visual));
    press(visual, "escape");
    next_frame(visual);
    assert!(!prompt_open(&app, visual));
    assert_new_window_key_opens_a_window(visual, "after the prompt");
}

#[gpui::test]
fn saved_builds_keeps_the_focus_when_its_search_field_gives_it_up(cx: &mut TestAppContext) {
    let Some((_fixture, app, visual)) = open_dirty_window("nested_search_blur", cx) else {
        return;
    };
    open_saved_builds(&app, visual);
    let search = visual.debug_bounds("builds-search");
    let close = visual.debug_bounds("saved-builds-modal-close");
    assert!(search.is_some() && close.is_some(), "Saved builds shows");
    let (search, close) = (search.unwrap_or_default(), close.unwrap_or_default());
    visual.simulate_mouse_down(search.center(), MouseButton::Left, Modifiers::default());
    // A mouse down on the title takes the focus from the search field.
    let title = point(search.left() + px(8.), close.center().y);
    visual.simulate_mouse_down(title, MouseButton::Left, Modifiers::default());
    visual.run_until_parked();
    next_frame(visual);

    let windows = window_count(visual);
    keys(visual, "secondary-n");
    assert_eq!(window_count(visual), windows, "no window opens");
    assert!(!builds_open(&app, visual), "New build of Saved builds acts");
}
