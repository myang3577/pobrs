//! The Window and Build rows of the quick switcher: Enter opens a saved build in this window,
//! Mod+Enter in a new window, and a window row brings that window to the front.

use gpui::{App, TestAppContext, VisualTestContext};
use pob_core::Game;
use pob_desktop::{DesktopApp, windows};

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

/// The saved build name and the level of the build of each window, in window order.
fn window_builds(cx: &App) -> Vec<(Option<String>, u32)> {
    cx.windows()
        .into_iter()
        .filter_map(|handle| handle.downcast::<DesktopApp>()?.read(cx).ok())
        .filter_map(|app| {
            let build = app.session().read(cx).build()?;
            Some((build.session.active_build_name.clone(), build.level))
        })
        .collect()
}

#[gpui::test]
fn enter_opens_a_saved_build_here_and_mod_enter_in_a_new_window(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("switcher_builds") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    seed_saved_build(&fixture, &data_dir, Game::Poe1, Some(42), BUILD);
    let (_app, _session, visual) = open_shell(&fixture, data_dir, cx);

    run("is:build switcher", "enter", visual);
    assert_eq!(
        visual.cx.update(|cx| window_builds(cx)),
        [(Some(BUILD.to_owned()), 42)]
    );

    visual.update(|_, cx| windows::open_new_window(cx));
    visual.run_until_parked();
    run("is:build switcher", "secondary-enter", visual);
    let builds = visual.cx.update(|cx| window_builds(cx));
    assert_eq!(builds.len(), 3, "{builds:?}");
    assert_eq!(builds[2], (Some(BUILD.to_owned()), 42));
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
