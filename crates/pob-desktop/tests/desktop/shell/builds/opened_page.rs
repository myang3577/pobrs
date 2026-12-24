//! The page that an opened build starts on.

use gpui::TestAppContext;
use pob_core::Game;
use pob_desktop::{DesktopApp, Page, TabId};

use crate::import::active_page;
use crate::items::ITEMS_XML;
use crate::shell::agents::{AgentWindow, notify_agent_change, open_agent_window};
use crate::shell::seed_saved_build;
use crate::support::app::{init_app, new_fixture, offline, open_shell, write_both_games};

const TREE: Option<Page> = Some(Page::Tab(TabId::Tree));

#[gpui::test]
fn a_build_opens_on_the_tree(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("opened_build_page") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir.clone(), cx);
    assert_eq!(active_page(&app, visual), TREE);
    seed_saved_build(&fixture, &data_dir, Game::Poe1, Some(42), "Saved");

    app.update(visual, |app, cx| app.select_tab(TabId::Notes, cx));
    session.update(visual, |session, cx| {
        session.load_saved_build("Saved".to_owned(), true, |_, _| {}, cx);
    });
    visual.run_until_parked();
    assert_eq!(active_page(&app, visual), TREE);

    app.update(visual, |app, cx| app.select_tab(TabId::Notes, cx));
    app.update(visual, DesktopApp::request_new_build);
    visual.run_until_parked();
    assert_eq!(active_page(&app, visual), TREE);

    app.update_in(visual, DesktopApp::request_close_build);
    visual.run_until_parked();
    assert_eq!(
        active_page(&app, visual),
        Some(Page::Builds),
        "the empty build does not cover the library"
    );
}

#[gpui::test]
fn a_build_that_an_agent_imports_keeps_the_page(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("opened_agent_build") else {
        return;
    };
    let sessions = init_app(&fixture, write_both_games(&fixture), offline(), cx);
    let opened = open_agent_window(&sessions, cx);
    assert!(opened.is_ok(), "{:?}", opened.as_ref().err());
    let Ok(AgentWindow {
        app,
        visual,
        session,
        ..
    }) = opened
    else {
        return;
    };
    let before = active_page(&app, visual);
    let imported = session.import_build(ITEMS_XML);
    assert!(imported.is_ok(), "{imported:?}");
    notify_agent_change(&session, "Agent import", Vec::new());
    visual.run_until_parked();
    let level = app.read_with(visual, |app, cx| {
        app.session().read(cx).build().map(|build| build.level)
    });
    assert_eq!(level, Some(50));
    assert_eq!(active_page(&app, visual), before);
}
