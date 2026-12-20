//! The error dialog: a panic in an operation of the session, the reports that the active window
//! shows in turn, and a build that does not load, which returns to the build list.

use std::cell::RefCell;
use std::fs;
use std::rc::Rc;

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use pob_build::SavedKind;
use pob_core::Game;
use pob_desktop::actions::CopyObject;
use pob_desktop::dialogs::builds::rules::SelectedRow;
use pob_desktop::windows::crash::{self, CrashKind, CrashReport};
use pob_desktop::{DesktopApp, EditOutcome};
use pob_fixtures::DesktopFixture;
use pob_session::{BuildView, SessionError};

use super::{open_dirty_shell, open_shell, seed_saved_build, write_both_games};
use crate::support::app::new_fixture;

#[expect(clippy::panic, reason = "The test edit panics on purpose.")]
fn fail() -> Result<BuildView, SessionError> {
    panic!("edit failed")
}

fn crash_message(app: &Entity<DesktopApp>, visual: &VisualTestContext) -> Option<String> {
    app.read_with(visual, |app, _| {
        app.crash().map(|crash| crash.message.clone())
    })
}

fn click(visual: &mut VisualTestContext, selector: &'static str) {
    let _ = visual.refresh();
    let bounds = visual.debug_bounds(selector);
    assert!(bounds.is_some(), "{selector} shows");
    if let Some(bounds) = bounds {
        visual.simulate_click(bounds.center(), Modifiers::default());
    }
    visual.run_until_parked();
}

#[gpui::test]
fn a_panic_in_an_edit_shows_the_error_dialog_and_keeps_the_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("crash_edit") else {
        return;
    };
    let (app, session, visual) = open_dirty_shell(&fixture, cx);

    let outcome = Rc::new(RefCell::new(None));
    let slot = Rc::clone(&outcome);
    session.update(visual, |s, cx| {
        s.run_edit_then(
            |_| fail(),
            move |result, _, _| *slot.borrow_mut() = Some(result),
            cx,
        );
    });
    visual.run_until_parked();
    assert_eq!(
        outcome.borrow().clone(),
        Some(EditOutcome::Failed(
            "an internal error stopped the operation: edit failed".to_owned()
        ))
    );
    let crash = app.read_with(visual, |app, _| app.crash().cloned());
    assert_eq!(
        crash.as_ref().map(|crash| crash.kind),
        Some(CrashKind::Operation)
    );
    assert_eq!(
        crash.as_ref().map(|crash| crash.message.as_str()),
        Some("edit failed")
    );
    let (level, dirty, error) = session.read_with(visual, |s, _| {
        (
            s.build().map(|build| build.level),
            s.build().is_some_and(|build| build.session.is_dirty),
            s.error().map(str::to_owned),
        )
    });
    assert_eq!(level, Some(42), "the build keeps its last good state");
    assert!(dirty, "the build keeps its unsaved change");
    assert_eq!(error, None, "the dialog shows the error, not the banner");

    visual.dispatch_action(CopyObject);
    let copied = visual.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied, crash.map(|crash| crash.log));
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert_eq!(
        crash_message(&app, visual),
        None,
        "Enter dismisses the dialog"
    );
    assert!(!app.read_with(visual, DesktopApp::has_open_modal));
}

#[gpui::test]
fn the_active_window_shows_each_report_in_turn(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("crash_reports") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);
    let report = |message: &str| CrashReport {
        kind: CrashKind::Task,
        message: message.to_owned(),
        log: format!("log of {message}"),
        log_file: None,
    };
    visual.update(|_, cx| {
        crash::show(report("first"), cx);
        crash::show(report("second"), cx);
    });
    visual.run_until_parked();
    assert_eq!(crash_message(&app, visual).as_deref(), Some("first"));

    click(visual, "crash-copy");
    let copied = visual.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("log of first"));
    click(visual, "crash-dismiss");
    assert_eq!(crash_message(&app, visual).as_deref(), Some("second"));
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert_eq!(
        crash_message(&app, visual),
        None,
        "Escape dismisses the dialog"
    );
}

/// Saves the build `Broken` in `fixture` and makes its file unreadable as a build.
fn seed_broken_build(fixture: &DesktopFixture, data_dir: &std::path::Path) {
    seed_saved_build(fixture, data_dir, Game::Poe1, Some(10), "Broken");
    let file = fixture.root().join("builds").join("Broken.xml");
    assert!(fs::write(file, "not a build").is_ok());
}

/// The error banner of `Saved builds`, when it is open.
fn builds_error(app: &Entity<DesktopApp>, visual: &VisualTestContext) -> Option<String> {
    let modal = app.read_with(visual, |app, _| app.builds_modal())?;
    modal.read_with(visual, |modal, _| {
        modal
            .banner()
            .filter(|banner| banner.is_error)
            .map(|banner| banner.message.clone())
    })
}

#[gpui::test]
fn a_last_build_that_does_not_open_returns_to_the_build_list(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("crash_last_build") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    seed_broken_build(&fixture, &data_dir);

    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    let error = builds_error(&app, visual);
    assert!(
        error
            .as_deref()
            .is_some_and(|error| error.starts_with("The last build did not open: ")),
        "{error:?}"
    );
    assert_eq!(
        session.read_with(visual, |s, _| s.error().map(str::to_owned)),
        None
    );
}

#[gpui::test]
fn a_guarded_load_that_fails_returns_to_the_build_list(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("crash_guarded_load") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    seed_broken_build(&fixture, &data_dir);
    // The launch opens a new build, not the broken build.
    assert!(fs::write(fixture.root().join("settings.json"), "{}").is_ok());

    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    session.update(visual, |s, cx| {
        s.run_edit(|session| session.update_notes("Unsaved".to_owned()), cx);
    });
    visual.run_until_parked();
    app.update_in(visual, |app, window, cx| {
        app.open_builds_dialog(None, window, cx);
    });
    visual.run_until_parked();
    let modal = app.read_with(visual, |app, _| app.builds_modal());
    assert!(modal.is_some(), "Saved builds opens");
    if let Some(modal) = modal {
        modal.update(visual, |modal, cx| {
            modal.open_row(
                SelectedRow {
                    kind: SavedKind::Build,
                    path: "Broken".to_owned(),
                },
                cx,
            );
        });
    }
    visual.run_until_parked();
    assert!(app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    app.update_in(visual, DesktopApp::discard_pending_guard);
    visual.run_until_parked();

    let error = builds_error(&app, visual);
    assert!(
        error.is_some(),
        "Saved builds shows why the build did not load"
    );
    assert_eq!(
        session.read_with(visual, |s, _| s.error().map(str::to_owned)),
        None
    );
}
