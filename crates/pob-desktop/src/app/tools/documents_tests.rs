//! Tests for two windows that show the same documents.

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_core::Game;

use crate::DesktopApp;
use crate::rail::ToolId;
use crate::tabs::test_shell::{TestShell, open_test_shell};

/// Opens a second window for the documents of `shell`.
fn second_window(shell: &TestShell<'_>) -> (Entity<DesktopApp>, VisualTestContext) {
    let documents = shell.app.read_with(shell.cx, |app, _| app.documents());
    let mut cx = shell.cx.cx.clone();
    let window = cx.add_window(|window, cx| DesktopApp::new(documents, window, cx));
    let mut visual = VisualTestContext::from_window(window.into(), &cx);
    visual.run_until_parked();
    let app = window.root(&mut visual);
    let app = app.unwrap_or_else(|_| unreachable!("the window is open"));
    (app, visual)
}

fn level(app: &Entity<DesktopApp>, cx: &VisualTestContext) -> Option<u32> {
    app.read_with(cx, |app, cx| {
        let build = app.session().read(cx).build()?;
        Some(build.level)
    })
}

#[gpui::test]
fn two_windows_share_the_edits_and_the_undo_history(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("documents_shared", (1280., 900.), cx) else {
        return;
    };
    let (other, mut visual) = second_window(&shell);
    let before = level(&shell.app, shell.cx);
    other.update(&mut visual, |app, cx| {
        app.session().update(cx, |session, cx| {
            session.set_build_header(Some(42), None, cx);
        });
    });
    visual.run_until_parked();
    assert_eq!(level(&shell.app, shell.cx), Some(42));
    let is_dirty = |app: &Entity<DesktopApp>, cx: &VisualTestContext| {
        app.read_with(cx, |app, cx| app.is_tool_dirty(ToolId::Builds, cx))
    };
    assert!(is_dirty(&shell.app, shell.cx) && is_dirty(&other, &visual));

    shell.cx.dispatch_action(crate::actions::Undo);
    shell.cx.run_until_parked();
    assert_eq!(level(&other, &visual), before);
}

#[gpui::test]
fn the_unsaved_work_counts_the_game_that_does_not_show(cx: &mut TestAppContext) {
    let Some(shell) = open_test_shell("documents_unsaved", (1280., 900.), cx) else {
        return;
    };
    let documents = shell.app.read_with(shell.cx, |app, _| app.documents());
    let unsaved = |cx: &VisualTestContext| {
        cx.read(|cx| [Game::Poe1, Game::Poe2].map(|game| documents.has_unsaved_work_in(game, cx)))
    };
    assert_eq!(unsaved(shell.cx), [false, false]);
    shell.session.update(shell.cx, |session, cx| {
        session.set_build_header(Some(42), None, cx);
    });
    shell.cx.run_until_parked();
    shell.session.update(shell.cx, |session, cx| {
        session.switch_game(Game::Poe2, cx);
    });
    shell.cx.run_until_parked();
    assert_eq!(unsaved(shell.cx), [true, false]);
    assert!(shell.cx.read(|cx| documents.has_unsaved_work(cx)));
}
