//! What the app tells agents: the session of the active window, and why the MCP endpoint did not
//! start. What agents change: the build of a window, which the window shows at once.

use std::io;

use gpui::TestAppContext;
use pob_core::Game;
use pob_desktop::{StartupBuild, windows};
use pob_session::edit::build_edits::BuildEdit;
use pob_session::{ChangeSource, SessionChange, SessionId, Sessions};
use rubigo::Toasts;

use crate::support::{init_app, new_fixture, open_app_window, write_both_games};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Tells the windows that an agent changed the build of the session `id`.
fn notify_agent_change(sessions: &Sessions, id: SessionId) {
    sessions.notify_change(&SessionChange {
        id,
        source: ChangeSource::Agent {
            label: "Agent edit".to_owned(),
        },
    });
}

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

#[gpui::test]
fn a_window_shows_the_edits_and_the_import_of_an_agent_at_once(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("agent_edits") else {
        return;
    };
    let sessions = init_app(&fixture, write_both_games(&fixture), cx);
    let result = show_agent_changes(&sessions, cx);
    assert!(result.is_ok(), "{result:?}");
}

fn show_agent_changes(sessions: &Sessions, cx: &mut TestAppContext) -> TestResult {
    let (_, controller, visual) = open_app_window(Game::Poe1, StartupBuild::New, cx);
    visual.run_until_parked();
    let id: SessionId = "w1".parse()?;
    let session = sessions.get(&id).ok_or("no session w1")?;
    let generation = controller.read_with(visual, |controller, _| controller.build_generation());

    let expected = session.revision()?;
    session.apply_edits(&[BuildEdit::SetLevel { level: 42 }], expected)?;
    notify_agent_change(sessions, id);
    visual.run_until_parked();
    let (level, can_undo, edited_generation) = controller.read_with(visual, |controller, _| {
        let build = controller.build();
        (
            build.map(|build| build.level),
            build.is_some_and(|build| build.session.can_undo),
            controller.build_generation(),
        )
    });
    assert_eq!(level, Some(42));
    assert!(can_undo, "the window can undo the edit of the agent");
    assert_eq!(edited_generation, generation, "an edit keeps the build");

    let xml = session
        .export_build()?
        .xml
        .replace("level=\"42\"", "level=\"7\"");
    session.import_build(&xml)?;
    notify_agent_change(sessions, id);
    visual.run_until_parked();
    let (level, imported_generation, unsaved) = controller.read_with(visual, |controller, _| {
        (
            controller.build().map(|build| build.level),
            controller.build_generation(),
            controller.has_unsaved_work(),
        )
    });
    assert_eq!(level, Some(7));
    assert!(
        imported_generation > generation,
        "an import replaces the build"
    );
    assert!(
        unsaved,
        "an imported build without a saved name is unsaved work"
    );
    Ok(())
}
