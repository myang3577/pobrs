//! The Window and Build rows of the quick switcher: Enter opens a saved build in this window,
//! Mod+Enter in a new window, and a window row brings that window to the front.

use gpui::{App, Entity, TestAppContext, VisualTestContext, WindowId};
use pob_core::Game;
use pob_desktop::{DesktopApp, windows};
use pob_fixtures::DesktopFixture;

use super::{open_shell, write_both_games};
use crate::shell::seed_saved_build;
use crate::support::app::new_fixture;

const BUILD: &str = "Switcher Build";

/// Opens the switcher, types `text`, and presses `submit`.
fn run(text: &str, submit: &str, visual: &mut VisualTestContext) {
    visual.simulate_keystrokes("secondary-k");
    visual.run_until_parked();
    visual.simulate_input(text);
    visual.run_until_parked();
    visual.simulate_keystrokes(submit);
    visual.run_until_parked();
}

/// The saved build name and the level of the build of each window, by window ID.
fn window_builds(cx: &App) -> Vec<(WindowId, Option<String>, u32)> {
    cx.windows()
        .into_iter()
        .filter_map(|handle| {
            let app = handle.downcast::<DesktopApp>()?.read(cx).ok()?;
            let build = app.session().read(cx).build()?;
            let name = build.session.active_build_name.clone();
            Some((handle.window_id(), name, build.level))
        })
        .collect()
}

fn saved_build(id: WindowId) -> (WindowId, Option<String>, u32) {
    (id, Some(BUILD.to_owned()), 42)
}

/// The shell of a new fixture `name` on a new build, with the saved build [`BUILD`] at level 42.
fn open_with_saved_build<'a>(
    name: &str,
    cx: &'a mut TestAppContext,
) -> Option<(
    DesktopFixture,
    Entity<DesktopApp>,
    &'a mut VisualTestContext,
)> {
    let fixture = new_fixture(name)?;
    let data_dir = write_both_games(&fixture);
    seed_saved_build(&fixture, &data_dir, Game::Poe1, Some(42), BUILD);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    // The saved build is also the last build, which the window opens with.
    session.update(visual, |session, cx| session.new_build(Game::Poe1, cx));
    visual.run_until_parked();
    Some((fixture, app, visual))
}

#[gpui::test]
fn enter_opens_a_saved_build_here_and_mod_enter_in_a_new_window(cx: &mut TestAppContext) {
    let Some((_fixture, _app, visual)) = open_with_saved_build("switcher_builds", cx) else {
        return;
    };
    let first = visual.update(|window, _| window.window_handle().window_id());

    run("is:build switcher", "enter", visual);
    assert_eq!(
        visual.cx.update(|cx| window_builds(cx)),
        [saved_build(first)]
    );

    visual.update(|_, cx| windows::open_new_window(cx));
    visual.run_until_parked();
    let before = visual.cx.update(|cx| window_builds(cx));
    run("is:build switcher", "secondary-enter", visual);
    let after = visual.cx.update(|cx| window_builds(cx));
    assert_eq!(after.len(), 3, "{after:?}");
    // The open windows keep their builds, and the new window has the saved build.
    assert!(
        before.iter().all(|window| after.contains(window)),
        "{after:?}"
    );
    let opened = after.iter().find(|window| !before.contains(window));
    assert_eq!(opened.map(|window| saved_build(window.0)).as_ref(), opened);
    assert_eq!(
        visual
            .cx
            .update(|cx| cx.active_window().map(|handle| handle.window_id())),
        opened.map(|window| window.0)
    );
}

#[gpui::test]
fn a_build_row_asks_about_unsaved_changes_first(cx: &mut TestAppContext) {
    let Some((_fixture, app, visual)) = open_with_saved_build("switcher_build_guard", cx) else {
        return;
    };
    let session = app.read_with(visual, |app, _| app.session().clone());
    session.update(visual, |session, cx| {
        session.run_edit(|session| session.update_notes("changed".to_owned()), cx);
    });
    visual.run_until_parked();

    run("is:build switcher", "enter", visual);
    assert!(app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    let loaded = session.read_with(visual, |session, _| {
        session
            .build()
            .and_then(|build| build.session.active_build_name.clone())
    });
    assert_eq!(loaded, None, "the build waits for the answer");
}

#[gpui::test]
fn a_window_row_brings_the_window_to_the_front(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("switcher_windows") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_app, _session, visual) = open_shell(&fixture, data_dir, cx);
    let first = visual.update(|window, _| window.window_handle().window_id());
    visual.update(|_, cx| windows::open_new_window(cx));
    visual.run_until_parked();
    let second = visual.update(|_, cx| {
        cx.windows()
            .into_iter()
            .map(|handle| handle.window_id())
            .find(|id| *id != first)
    });
    assert!(second.is_some(), "a second window opens");
    visual.update(|window, _| window.activate_window());
    visual.run_until_parked();

    run("is:window", "enter", visual);
    assert_eq!(
        visual.update(|_, cx| cx.active_window().map(|handle| handle.window_id())),
        second
    );
}
