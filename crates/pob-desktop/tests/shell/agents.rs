//! What the app tells agents: the session of the active window, and why the MCP endpoint did not
//! start.

use std::io;

use gpui::TestAppContext;
use pob_core::Game;
use pob_desktop::{StartupBuild, windows};
use pob_session::Sessions;
use rubigo::Toasts;

use crate::support::{init_app, new_fixture, open_app_window, write_both_games};

fn focused(sessions: &Sessions) -> Vec<(String, bool)> {
    sessions
        .list()
        .into_iter()
        .map(|entry| (entry.id.to_string(), entry.focused))
        .collect()
}

#[gpui::test]
fn the_session_of_the_active_window_is_focused(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("focused_session") else {
        return;
    };
    let sessions = init_app(&fixture, write_both_games(&fixture), cx);
    let (_, _, first) = open_app_window(Game::Poe1, StartupBuild::New, cx);
    let first = first.update(|window, _| window.window_handle());
    let _ = open_app_window(Game::Poe1, StartupBuild::New, cx);
    assert_eq!(
        focused(&sessions),
        [("w1".to_owned(), false), ("w2".to_owned(), true)]
    );

    let _ = first.update(cx, |_, window, _| window.activate_window());
    cx.run_until_parked();
    assert_eq!(
        focused(&sessions),
        [("w1".to_owned(), true), ("w2".to_owned(), false)]
    );
}

#[gpui::test]
fn an_endpoint_that_did_not_start_shows_why_in_the_first_window(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("endpoint_error") else {
        return;
    };
    let _ = init_app(&fixture, write_both_games(&fixture), cx);
    let opening = cx.update(|cx| windows::open_window(Game::Poe1, StartupBuild::New, cx));
    let in_use = io::Error::new(io::ErrorKind::AddrInUse, "Address already in use");
    cx.update(|cx| windows::serve_agents(Err(in_use), opening, cx));
    cx.run_until_parked();

    let window = cx.windows().into_iter().next();
    assert!(window.is_some(), "the window opens");
    let Some(window) = window else {
        return;
    };
    let messages = cx.update(|cx| Toasts::messages(window.window_id(), cx));
    assert_eq!(messages.len(), 1);
    assert!(
        messages[0].starts_with("Agents cannot connect\n")
            && messages[0].contains("127.0.0.1:7627: Address already in use"),
        "{}",
        messages[0]
    );
}
