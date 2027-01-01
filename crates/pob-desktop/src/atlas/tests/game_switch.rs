//! GPUI tests for game switches: each game keeps its page and its open documents, and a close or a
//! quit protects the documents of both games.

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_core::Game;

use super::{
    START_NEIGHBOR_A, active_game, assert_dirty_guard, click, click_node, discard_guard,
    edit_notes, open_game_window, open_home, poe2::POE2_BREACH_NODE, row, save_atlas_as, settle,
    show_atlas_tree, snapshot, switch_game,
};
use crate::actions::Quit;
use crate::atlas::controller::AtlasController;
use crate::dialogs::save_as::SaveAsModal;
use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::tabs::TabId;
use crate::widgets::document_list::EntryKind;
use crate::{DesktopApp, SessionController, windows};
use crate::{home::document_home::DocumentHome, rail::ToolId};

/// The page of the active game: its tab, its tool, and whether each home page is open.
fn page(
    app: &Entity<DesktopApp>,
    visual: &VisualTestContext,
) -> (Option<TabId>, Option<ToolId>, bool, bool) {
    app.read_with(visual, |app, _| {
        (
            app.active_tab(),
            app.active_tool(),
            app.is_tool_home_open(ToolId::Builds),
            app.is_tool_home_open(ToolId::Atlas),
        )
    })
}

fn document(game: Game, tool: ToolId, name: Option<&str>) -> DirtyDocument {
    DirtyDocument {
        game,
        tool,
        name: name.map(str::to_owned),
    }
}

/// Opens the named build `Slayer` and the named atlas tree `Mapping`, each with an unsaved change.
fn change_named_documents(
    app: &Entity<DesktopApp>,
    session: &Entity<SessionController>,
    visual: &mut VisualTestContext,
) {
    session.update(visual, |s, cx| {
        s.save_build("Slayer".to_owned(), |_, _| {}, cx);
    });
    edit_notes(session, "PoE 1 draft", visual);
    show_atlas_tree(app, visual);
    save_atlas_as(app, visual, "Mapping");
    click_node(app, visual, START_NEIGHBOR_A);
}

#[gpui::test]
fn a_switch_back_shows_the_page_and_the_build_of_the_game(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("game_switch_page", Game::Poe1, cx)
    else {
        return;
    };
    let visual = &mut visual;
    let startup = page(&app, visual);
    assert_eq!(
        startup,
        (Some(TabId::Tree), Some(ToolId::Builds), false, false)
    );
    app.update(visual, |app, cx| app.select_tab(TabId::Items, cx));
    edit_notes(&session, "Draft", visual);
    session.update(visual, |s, cx| s.set_build_header(Some(20), None, cx));
    session.update(visual, SessionController::undo);
    open_home(&app, visual);
    let poe1 = page(&app, visual);
    assert_eq!(poe1, (Some(TabId::Items), Some(ToolId::Atlas), false, true));
    let build = session.read_with(visual, |s, _| s.build().cloned());

    switch_game(&app, Game::Poe2, visual);
    assert_eq!(page(&app, visual), startup, "a new page starts as a window");
    app.update_in(visual, |app, window, cx| {
        app.select_tab(TabId::Notes, cx);
        app.open_builds_home(None, window, cx);
    });
    settle(visual);
    let poe2 = page(&app, visual);
    assert_eq!(
        poe2,
        (Some(TabId::Notes), Some(ToolId::Builds), true, false)
    );

    switch_game(&app, Game::Poe1, visual);
    assert_eq!(page(&app, visual), poe1);
    assert_eq!(session.read_with(visual, |s, _| s.build().cloned()), build);
    let session_view = build.map(|build| build.session);
    assert!(session_view.is_some_and(|s| s.is_dirty && s.can_undo && s.can_redo));
    switch_game(&app, Game::Poe2, visual);
    assert_eq!(page(&app, visual), poe2);
}

#[gpui::test]
fn fast_switches_end_on_the_last_game(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("game_switch_fast", Game::Poe1, cx)
    else {
        return;
    };
    let visual = &mut visual;
    edit_notes(&session, "Draft", visual);
    app.update(visual, |app, cx| {
        for game in [Game::Poe2, Game::Poe1, Game::Poe2, Game::Poe1] {
            app.request_switch_game(game, cx);
        }
    });
    settle(visual);
    assert_eq!(active_game(&session, visual), Game::Poe1);
    assert_eq!(snapshot(&app, visual).tree.game, Game::Poe1);
    let notes = session.read_with(visual, |s, _| s.build().map(|build| build.notes.clone()));
    assert_eq!(notes.as_deref(), Some("Draft"));
}

#[gpui::test]
fn an_atlas_tree_of_the_other_game_opens_on_the_page_of_its_game(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("game_switch_atlas_open", Game::Poe2, cx)
    else {
        return;
    };
    let visual = &mut visual;
    show_atlas_tree(&app, visual);
    click_node(&app, visual, POE2_BREACH_NODE);
    save_atlas_as(&app, visual, "Breach");
    click_node(&app, visual, POE2_BREACH_NODE);
    app.update_in(visual, |app, window, cx| {
        app.open_builds_home(None, window, cx);
    });
    switch_game(&app, Game::Poe1, visual);
    edit_notes(&session, "Draft", visual);

    // The open asks about the changed PoE 2 tree, and not about the PoE 1 build.
    let home = open_home(&app, visual);
    home.update(visual, |home, cx| {
        home.open_row(row(EntryKind::Document, "Breach"), cx);
    });
    settle(visual);
    let changed = document(Game::Poe2, ToolId::Atlas, Some("Breach"));
    assert_dirty_guard(&app, &[changed], visual);
    discard_guard(&app, visual);
    assert_eq!(active_game(&session, visual), Game::Poe2);
    assert_eq!(snapshot(&app, visual).points.used, 1);
    let (_, tool, _, is_atlas_home_open) = page(&app, visual);
    assert_eq!((tool, is_atlas_home_open), (Some(ToolId::Atlas), false));
}

#[gpui::test]
fn a_close_lists_and_saves_the_documents_of_both_games(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("game_switch_close", Game::Poe1, cx)
    else {
        return;
    };
    let visual = &mut visual;
    let has_unsaved_work = |game, visual: &VisualTestContext| {
        app.read_with(visual, |app, cx| {
            app.documents().has_unsaved_work_in(game, cx)
        })
    };
    change_named_documents(&app, &session, visual);
    assert!(has_unsaved_work(Game::Poe1, visual) && !has_unsaved_work(Game::Poe2, visual));

    // Close asks about hidden documents, also when the shown game has no unsaved work.
    switch_game(&app, Game::Poe2, visual);
    assert!(has_unsaved_work(Game::Poe1, visual) && !has_unsaved_work(Game::Poe2, visual));
    let poe1 = [
        document(Game::Poe1, ToolId::Builds, Some("Slayer")),
        document(Game::Poe1, ToolId::Atlas, Some("Mapping")),
    ];
    assert!(!visual.simulate_close());
    settle(visual);
    assert_dirty_guard(&app, &poe1, visual);
    click(visual, "unsaved-cancel");
    assert!(has_unsaved_work(Game::Poe1, visual));

    // An unnamed PoE 2 build joins them. The window then shows PoE 1.
    edit_notes(&session, "PoE 2 draft", visual);
    switch_game(&app, Game::Poe1, visual);
    assert!(!visual.simulate_close());
    settle(visual);
    let [build, tree] = poe1;
    let all = [build, tree, document(Game::Poe2, ToolId::Builds, None)];
    assert_dirty_guard(&app, &all, visual);

    // Save writes the named documents, and names the hidden build in Save As.
    click(visual, "unsaved-save");
    let modal = app.read_with(visual, |app, _| app.save_as_modal());
    let Some(modal) = modal else {
        unreachable!("Save As names the PoE 2 build");
    };
    assert!(!has_unsaved_work(Game::Poe1, visual) && has_unsaved_work(Game::Poe2, visual));
    modal.update(visual, |modal, cx| modal.set_name("Witch", cx));
    modal.update(visual, SaveAsModal::submit_save);
    settle(visual);
    assert!(!app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    assert!(!has_unsaved_work(Game::Poe2, visual));
    let builds = session.read_with(visual, |s, _| {
        let list = s.build_session().library().list_saved_builds();
        list.map(|list| list.builds.into_iter().map(|b| b.path).collect::<Vec<_>>())
    });
    assert_eq!(builds.unwrap_or_default(), ["Slayer", "Witch"]);
}

#[gpui::test]
fn a_close_saves_the_named_documents_of_the_hidden_game(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("game_switch_close_hidden", Game::Poe1, cx)
    else {
        return;
    };
    let visual = &mut visual;
    change_named_documents(&app, &session, visual);
    switch_game(&app, Game::Poe2, visual);

    assert!(!visual.simulate_close());
    settle(visual);
    click(visual, "unsaved-save");
    assert!(!app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    let (xml, tree) = session.read_with(visual, |s, _| {
        let library = s.build_session().library();
        let xml = std::fs::read_to_string(library.builds_dir().join("Slayer.xml"));
        (xml, library.load_atlas_tree("Mapping"))
    });
    assert!(xml.is_ok_and(|xml| xml.contains("PoE 1 draft")));
    assert!(tree.is_ok_and(|tree| tree.allocated_points() == 1));
}

#[gpui::test]
fn a_quit_asks_about_the_hidden_game_and_again_after_a_change(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut first))) =
        open_game_window("game_switch_quit", Game::Poe1, cx)
    else {
        return;
    };
    let (second, second_session, mut other) = super::open_isolated_window(Game::Poe1, cx);
    edit_notes(&session, "Draft", &mut first);
    switch_game(&app, Game::Poe2, &mut first);
    edit_notes(&second_session, "Other window", &mut other);
    let hidden = [document(Game::Poe1, ToolId::Builds, None)];

    first.dispatch_action(Quit);
    cx.run_until_parked();
    assert_dirty_guard(&app, &hidden, &first);
    discard_guard(&app, &mut first);
    assert!(second.read_with(&other, |app, _| app.is_unsaved_prompt_open()));

    // The answer of the first window does not cover a later change of the PoE 2 tree.
    let controller = app.read_with(&first, |app, _| app.atlas_controller().clone());
    controller.update(&mut first, AtlasController::add_loadout);
    settle(&mut first);
    discard_guard(&second, &mut other);
    assert!(!cx.update(|cx| windows::is_quitting(cx)));
    let [hidden] = hidden;
    let both = [hidden, document(Game::Poe2, ToolId::Atlas, None)];
    assert_dirty_guard(&app, &both, &first);
    discard_guard(&app, &mut first);
    assert!(cx.update(|cx| windows::is_quitting(cx)));
}

/// The prompt is about the tree of one game, so a switch while it shows does not change what its
/// answer replaces.
#[gpui::test]
fn a_new_tree_replaces_only_the_tree_that_the_prompt_names(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("game_switch_new_atlas", Game::Poe2, cx)
    else {
        return;
    };
    let visual = &mut visual;
    show_atlas_tree(&app, visual);
    click_node(&app, visual, POE2_BREACH_NODE);
    switch_game(&app, Game::Poe1, visual);
    show_atlas_tree(&app, visual);
    click_node(&app, visual, START_NEIGHBOR_A);

    app.update_in(visual, DesktopApp::request_new_atlas_tree);
    session.update(visual, |session, cx| session.switch_game(Game::Poe2, cx));
    settle(visual);
    assert_dirty_guard(&app, &[document(Game::Poe1, ToolId::Atlas, None)], visual);
    discard_guard(&app, visual);
    let tree = snapshot(&app, visual);
    assert_eq!((tree.tree.game, tree.points.used), (Game::Poe1, 0));
    assert_eq!(active_game(&session, visual), Game::Poe1);

    switch_game(&app, Game::Poe2, visual);
    let tree = snapshot(&app, visual);
    assert_eq!((tree.points.used, tree.is_dirty), (1, true));
}
