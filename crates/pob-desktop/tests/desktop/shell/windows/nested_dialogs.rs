//! Ctrl/Cmd+N after nested dialogs and prompts: the unsaved-changes prompt that the Builds home
//! page opens, the `Save As` dialog that the prompt opens for unnamed builds, the inline Delete
//! prompt of Builds home, and its search field that gives up the focus. The focus stays in the
//! open page or dialog, or goes back to the shell, so that the key acts at once.

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, Window};
use pob_core::Game;
use pob_desktop::home::document_home::DocumentHome;
use pob_desktop::widgets::document_list::{EntryId, EntryKind};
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

/// More frames than a dialog needs to open or close.
const FRAMES: usize = 4;

/// Runs the next-frame callbacks until none are left, as the frame loop of the platform does.
fn next_frame(visual: &mut VisualTestContext) {
    // A toast that fades in asks for each next frame, so the frames do not end.
    for _ in 0..FRAMES {
        if visual.update(Window::simulate_next_frame) == 0 {
            break;
        }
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

fn builds_home_open(app: &Entity<DesktopApp>, visual: &VisualTestContext) -> bool {
    app.read_with(visual, |app, _| app.is_builds_home_open())
}

fn save_as_open(app: &Entity<DesktopApp>, visual: &VisualTestContext) -> bool {
    app.read_with(visual, |app, _| app.is_save_as_open())
}

fn prompt_open(app: &Entity<DesktopApp>, visual: &VisualTestContext) -> bool {
    app.read_with(visual, |app, _| app.is_unsaved_prompt_open())
}

fn open_builds_home(app: &Entity<DesktopApp>, visual: &mut VisualTestContext) {
    app.update_in(visual, |app, window, cx| {
        app.open_builds_home(None, window, cx);
    });
    visual.run_until_parked();
    next_frame(visual);
    assert!(builds_home_open(app, visual));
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
fn new_window_key_works_after_the_prompt_that_builds_home_opened(cx: &mut TestAppContext) {
    let Some((_fixture, app, visual)) = open_dirty_window("nested_prompt_new_window", cx) else {
        return;
    };
    for close in ["escape", "unsaved-cancel"] {
        open_builds_home(&app, visual);
        let search = visual.debug_bounds("builds-search");
        assert!(search.is_some(), "the search field of Builds home shows");
        // A mouse down focuses the field without a click.
        visual.simulate_mouse_down(
            search.unwrap_or_default().center(),
            MouseButton::Left,
            Modifiers::default(),
        );
        // New build in Builds home asks about the unsaved changes.
        keys(visual, "secondary-n");
        assert!(!builds_home_open(&app, visual));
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
fn new_window_key_works_after_save_as_that_the_prompt_opened(cx: &mut TestAppContext) {
    let Some((_fixture, app, visual)) = open_dirty_window("nested_naming_new_window", cx) else {
        return;
    };
    for close in ["escape", "save-as-modal-close"] {
        app.update(visual, DesktopApp::request_new_build);
        visual.run_until_parked();
        next_frame(visual);
        // Save of an unnamed build opens Save As (titled "Save") to name it.
        click(visual, "unsaved-save");
        assert!(save_as_open(&app, visual));
        if close == "escape" {
            press(visual, "escape");
            next_frame(visual);
        } else {
            click(visual, close);
        }
        assert!(!save_as_open(&app, visual), "{close} closes Save As");
        assert!(!prompt_open(&app, visual), "{close} cancels the guard");
        assert_new_window_key_opens_a_window(visual, close);
    }
}

#[gpui::test]
fn builds_home_keeps_the_focus_after_its_delete_prompt(cx: &mut TestAppContext) {
    let Some((_fixture, app, visual)) = open_dirty_window("nested_delete_prompt", cx) else {
        return;
    };
    let session = app.read_with(visual, |app, _| app.session().clone());
    session.update(visual, |session, cx| {
        session.save_build("Doomed".to_owned(), |_, _| {}, cx);
    });
    visual.run_until_parked();
    open_builds_home(&app, visual);
    let home = app.read_with(visual, |app, _| app.builds_home());
    let Some(home) = home else {
        return;
    };
    home.update_in(visual, |home, window, cx| {
        let row = EntryId {
            kind: EntryKind::Document,
            path: "Doomed".to_owned(),
        };
        home.start_row_action(row, "delete", window, cx);
    });
    visual.run_until_parked();
    next_frame(visual);
    click(visual, "builds-delete-confirm");
    assert!(builds_home_open(&app, visual), "Builds home stays open");

    // The key is New build of Builds home, which asks about the build that has no file now.
    let windows = window_count(visual);
    keys(visual, "secondary-n");
    assert_eq!(window_count(visual), windows, "no window opens");
    assert!(!builds_home_open(&app, visual));
    assert!(prompt_open(&app, visual));
    press(visual, "escape");
    next_frame(visual);
    assert!(!prompt_open(&app, visual));
    assert_new_window_key_opens_a_window(visual, "after the prompt");
}

#[gpui::test]
fn builds_home_keeps_the_focus_when_its_search_field_gives_it_up(cx: &mut TestAppContext) {
    let Some((_fixture, app, visual)) = open_dirty_window("nested_search_blur", cx) else {
        return;
    };
    open_builds_home(&app, visual);
    let search = visual.debug_bounds("builds-search");
    let title = visual.debug_bounds("builds-home-title");
    assert!(search.is_some() && title.is_some(), "Builds home shows");
    let (search, title) = (search.unwrap_or_default(), title.unwrap_or_default());
    visual.simulate_mouse_down(search.center(), MouseButton::Left, Modifiers::default());
    // A mouse down on the title takes the focus from the search field.
    visual.simulate_mouse_down(title.center(), MouseButton::Left, Modifiers::default());
    visual.run_until_parked();
    next_frame(visual);

    let windows = window_count(visual);
    keys(visual, "secondary-n");
    assert_eq!(window_count(visual), windows, "no window opens");
    assert!(
        !builds_home_open(&app, visual),
        "New build of Builds home acts"
    );
}
