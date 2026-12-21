//! Regression tests for shell focus, global quit, close build, breakdown popovers, and queue
//! ordering.

use gpui::{Entity, Focusable, Modifiers, TestAppContext, VisualTestContext, Window};
use pob_core::Game;
use pob_desktop::actions::{CloseBuild, Quit, Redo, Undo};
use pob_desktop::tabs::TabId;
use pob_desktop::{DesktopApp, SessionController, windows};

use super::{level_and_history, open_shell, seed_saved_build, write_both_games};
use crate::support::app::new_fixture;

fn game_and_level(
    session: &Entity<SessionController>,
    visual: &VisualTestContext,
) -> (Game, Option<u32>) {
    session.read_with(visual, |s, _| (s.active_game(), s.build().map(|b| b.level)))
}

#[gpui::test]
fn root_focus_and_global_quit_work_on_launch_and_after_blur(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("focus_quit") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);

    // DesktopApp focuses its root handle automatically without manual focus setup.
    let focused_at_launch = visual.update(|window, cx| {
        let handle = app.read(cx).focus_handle(cx);
        handle.is_focused(window)
    });
    assert!(focused_at_launch, "DesktopApp must focus itself on open");
    assert!(
        visual.update(|window, cx| window.is_action_available(&Quit, cx)),
        "Quit must be available at launch"
    );

    // Shell shortcuts work immediately via keystrokes.
    visual.simulate_keystrokes("secondary-o");
    visual.run_until_parked();
    assert!(app.read_with(visual, |view, _| view.builds_home().is_some()));
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(app.read_with(visual, |view, _| view.builds_home().is_none()));

    // Dirty Quit while focus is None still routes through the guarded quit prompt.
    session.update(visual, |s, cx| {
        s.run_edit(|session| session.update_notes("Unsaved".to_owned()), cx);
    });
    visual.run_until_parked();
    visual.update(|window, cx| {
        window.blur(cx);
        assert!(
            window.is_action_available(&Quit, cx),
            "Quit must remain available while window focus is None"
        );
    });
    visual.dispatch_action(Quit);
    visual.run_until_parked();
    assert!(
        app.read_with(visual, |view, _| view.is_unsaved_prompt_open()),
        "dirty Quit must prompt even when window focus is None"
    );
    app.update(visual, DesktopApp::cancel_pending_guard);
    visual.run_until_parked();
    assert!(!visual.update(|_, cx| windows::is_quitting(cx)));

    // After blur + frame settle, DesktopApp restores root focus so shortcuts keep working.
    visual.update(Window::blur);
    visual.run_until_parked();
    visual.simulate_keystrokes("secondary-o");
    visual.run_until_parked();
    assert!(
        app.read_with(visual, |view, _| view.builds_home().is_some()),
        "root focus must recover after blur"
    );
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();

    // Clean Quit after window.blur quits without an unsaved-changes prompt.
    session.update(visual, |s, cx| s.new_build(Game::Poe1, cx));
    visual.run_until_parked();
    visual.update(Window::blur);
    visual.dispatch_action(Quit);
    visual.run_until_parked();
    assert!(!app.read_with(visual, |view, _| view.is_unsaved_prompt_open()));
    assert!(visual.update(|_, cx| windows::is_quitting(cx)));
}

#[gpui::test]
fn close_build_starts_clean_build_and_guards_dirty_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("close_build") else {
        return;
    };
    let data_dir = write_both_games(&fixture);

    // Seed a saved level-77 PoE 1 build so CloseBuild resets a clean non-default build.
    seed_saved_build(
        &fixture,
        &data_dir,
        Game::Poe1,
        Some(77),
        "Saved Close Target",
    );

    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    assert_eq!(game_and_level(&session, visual), (Game::Poe1, Some(77)));
    assert!(!session.read_with(visual, |s, _| s.is_dirty()));

    // Ctrl+W on a clean build starts a clean level-1 build of the same game and opens the Builds
    // home page.
    visual.simulate_keystrokes("ctrl-w");
    visual.run_until_parked();
    assert_eq!(game_and_level(&session, visual), (Game::Poe1, Some(1)));
    assert_eq!(
        session.read_with(visual, |s, _| {
            s.build().and_then(|b| b.session.active_build_name.clone())
        }),
        None
    );
    assert!(
        app.read_with(visual, |view, _| view.is_builds_home_open()),
        "Ctrl+W must open Builds home after closing a clean build"
    );
    app.update(visual, DesktopApp::close_builds_home);
    visual.run_until_parked();

    // Dirty build: Ctrl+W prompts before replacing the build.
    session.update(visual, |s, cx| {
        s.set_build_header(Some(42), "Marauder".to_owned(), None, None, cx);
    });
    visual.run_until_parked();
    visual.dispatch_action(CloseBuild);
    visual.run_until_parked();
    assert!(app.read_with(visual, |view, _| view.is_unsaved_prompt_open()));
    assert_eq!(game_and_level(&session, visual), (Game::Poe1, Some(42)));

    // Canceling keeps edits; discarding resets to a clean build and opens the Builds home page.
    app.update(visual, DesktopApp::cancel_pending_guard);
    visual.run_until_parked();
    // Flush entities dropped by the test-mode frame redraw so ModalState release restores focus.
    visual.update(|_, _| {});
    visual.run_until_parked();
    assert_eq!(game_and_level(&session, visual), (Game::Poe1, Some(42)));

    visual.dispatch_action(CloseBuild);
    visual.run_until_parked();
    assert!(
        app.read_with(visual, |view, _| view.is_unsaved_prompt_open()),
        "second CloseBuild must reopen the unsaved-changes prompt"
    );
    app.update_in(visual, |view, window, cx| {
        view.discard_pending_guard(window, cx);
    });
    visual.run_until_parked();
    assert!(
        session.read_with(visual, |s, _| s.error().is_none()),
        "discarding CloseBuild should not error: {:?}",
        session.read_with(visual, |s, _| s.error().map(str::to_owned))
    );
    assert_eq!(game_and_level(&session, visual), (Game::Poe1, Some(1)));
    assert!(!session.read_with(visual, |s, _| s.is_dirty()));
    assert!(app.read_with(visual, |view, _| view.is_builds_home_open()));
}

#[gpui::test]
fn pinned_breakdown_refetches_on_edit_unpins_on_escape_and_clears_on_replace(
    cx: &mut TestAppContext,
) {
    let Some(fixture) = new_fixture("breakdown_pin") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    let sidebar = app.read_with(visual, |view, _| view.sidebar().clone());

    // Find the first evaluated sidebar row that has a non-empty breakdown.
    let target_key = session.read_with(visual, |s, _| {
        let build = s.build()?;
        let session = s.build_session();
        build
            .sidebar
            .player
            .iter()
            .flatten()
            .filter_map(|row| row.breakdown.as_deref())
            .find(|key| session.sidebar_breakdown(key).ok().flatten().is_some())
            .map(str::to_owned)
    });
    assert!(
        target_key.is_some(),
        "evaluated fixture build should have at least one sidebar breakdown row"
    );
    let Some(key) = target_key else {
        return;
    };

    let selector: &'static str = Box::leak(format!("sidebar-stat-{key}").into_boxed_str());
    let bounds = visual.debug_bounds(selector);
    assert!(
        bounds.is_some(),
        "stat row {selector} should have painted bounds"
    );
    let Some(row_bounds) = bounds else {
        return;
    };

    // Clicking the painted stat row pins its breakdown and loads it.
    visual.simulate_click(row_bounds.center(), Modifiers::default());
    visual.run_until_parked();
    assert_eq!(
        sidebar.read_with(visual, |s, _| s.pinned_breakdown_key().map(str::to_owned)),
        Some(key.clone())
    );
    assert!(
        sidebar.read_with(visual, |s, _| s.has_loaded_breakdown(&key)),
        "pinned breakdown should load after click"
    );

    // Editing the build bumps revision and automatically re-fetches the pinned breakdown.
    session.update(visual, |s, cx| {
        s.set_build_header(Some(50), "Marauder".to_owned(), None, None, cx);
    });
    visual.run_until_parked();
    assert_eq!(
        sidebar.read_with(visual, |s, _| s.pinned_breakdown_key().map(str::to_owned)),
        Some(key.clone()),
        "pinned breakdown should remain pinned across edits"
    );
    assert!(
        sidebar.read_with(visual, |s, _| s.has_loaded_breakdown(&key)),
        "pinned breakdown should re-fetch at the new revision"
    );

    // Escape unpins the pinned breakdown.
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(
        !sidebar.read_with(visual, |s, _| s.has_pinned_breakdown()),
        "Escape must unpin the sidebar breakdown popover"
    );

    // Re-pin, then replace the build (switch game): pin must clear.
    let bounds = visual.debug_bounds(selector);
    assert!(
        bounds.is_some(),
        "stat row {selector} should still have painted bounds"
    );
    let Some(row_bounds) = bounds else {
        return;
    };
    visual.simulate_click(row_bounds.center(), Modifiers::default());
    visual.run_until_parked();
    assert!(sidebar.read_with(visual, |s, _| s.has_pinned_breakdown()));

    session.update(visual, |s, cx| s.switch_game(Game::Poe2, cx));
    visual.run_until_parked();
    assert!(
        !sidebar.read_with(visual, |s, _| s.has_pinned_breakdown()),
        "replacing the build must clear any pinned breakdown"
    );
}

#[gpui::test]
fn queued_edit_from_stale_generation_is_dropped(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("stale_gen") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_app, session, visual) = open_shell(&fixture, data_dir, cx);

    // Enqueue a build replacement and, before it completes, queue an edit captured from the
    // previous PoE 1 generation.
    session.update(visual, |s, cx| {
        s.switch_game(Game::Poe2, cx);
        s.set_build_header(Some(88), "Witch".to_owned(), None, None, cx);
    });
    visual.run_until_parked();

    assert_eq!(
        session.read_with(visual, |s, _| s.active_game()),
        Game::Poe2
    );
    assert_eq!(
        session.read_with(visual, |s, _| s.build().map(|b| b.level)),
        Some(1),
        "stale edit from previous generation must be dropped"
    );
    assert!(
        session.read_with(visual, |s, _| s.error().is_none()),
        "dropped stale edit must not emit an error banner"
    );
}

#[gpui::test]
fn rapid_undo_and_redo_ignore_empty_stack_without_error(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("rapid_history") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_app, session, visual) = open_shell(&fixture, data_dir, cx);

    // Undo and redo on an empty stack are silent no-ops.
    visual.dispatch_action(Undo);
    visual.dispatch_action(Redo);
    visual.run_until_parked();
    assert_eq!(level_and_history(&session, visual), (1, false, false));
    assert!(session.read_with(visual, |s, _| s.error().is_none()));

    // Queue an edit followed immediately by two Undos and a Redo while the cached view still
    // reports can_undo == false and can_redo == false.
    session.update(visual, |s, cx| {
        s.set_build_header(Some(50), "Marauder".to_owned(), None, None, cx);
        s.undo(cx);
        s.undo(cx);
        s.redo(cx);
    });
    visual.run_until_parked();

    assert_eq!(level_and_history(&session, visual), (50, true, false));
    assert!(
        session.read_with(visual, |s, _| s.error().is_none()),
        "extra Undo on empty stack must not show an error banner"
    );
}

#[gpui::test]
fn cancelling_unsaved_guard_keeps_focus_in_notes_text_field(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("guard_cancel_notes_focus") else {
        return;
    };
    let (app, session, visual) = open_shell(&fixture, write_both_games(&fixture), cx);
    app.update(visual, |app, cx| app.select_tab(TabId::Notes, cx));
    visual.run_until_parked();

    let notes_focus = app.read_with(visual, |app, cx| {
        app.notes_tab().read(cx).area().focus_handle(cx)
    });
    visual.update(|window, cx| window.focus(&notes_focus, cx));
    visual.simulate_keystrokes("draft");
    visual.run_until_parked();
    assert!(session.read_with(visual, |s, _| s.has_unsaved_work()));
    assert!(
        visual.update(|window, _| notes_focus.is_focused(window)),
        "Notes text area must be focused before opening the guard"
    );

    for close in ["escape", "unsaved-cancel"] {
        app.update(visual, DesktopApp::request_new_build);
        visual.run_until_parked();
        while visual.update(Window::simulate_next_frame) > 0 {
            visual.run_until_parked();
        }
        assert!(
            app.read_with(visual, |view, _| view.is_unsaved_prompt_open()),
            "{close}: unsaved-changes prompt must open"
        );

        if close == "escape" {
            visual.simulate_keystrokes("escape");
        } else {
            let bounds = visual.debug_bounds(close);
            assert!(bounds.is_some(), "{close} button must render");
            if let Some(bounds) = bounds {
                visual.simulate_click(bounds.center(), Modifiers::default());
            }
        }
        visual.run_until_parked();
        while visual.update(Window::simulate_next_frame) > 0 {
            visual.run_until_parked();
        }
        assert!(
            !app.read_with(visual, |view, _| view.is_unsaved_prompt_open()),
            "{close}: unsaved-changes prompt must close"
        );
        assert!(
            visual.update(|window, _| notes_focus.is_focused(window)),
            "{close}: cancelling the guard must restore focus to the Notes text area"
        );
    }
}
