//! GPUI tests for builds of the other game: a saved build, a build file, or a build code of the
//! other game asks once about every tool, then the window switches the game and starts a new
//! atlas tree of it.

use std::path::PathBuf;

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_build::ImportTarget;
use pob_core::Game;
use pob_core::codec::encode_share_code;

use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::home::document_home::DocumentHome;
use crate::rail::ToolId;
use crate::tabs::import::ImportRequest;
use crate::widgets::document_list::EntryKind;
use crate::{DesktopApp, SessionController};

use super::{
    START_NEIGHBOR_A, active_game, assert_dirty_guard, atlas_parts, click, click_node,
    discard_guard, open_game_window, row, save_atlas_as, settle, show_atlas_tree, snapshot,
};

const POE1_XML: &str = r#"<PathOfBuilding><Build level="40" targetVersion="3_0" className="Witch"/>
<Tree activeSpec="1"><Spec treeVersion="3_30" classId="3"/></Tree></PathOfBuilding>"#;

const POE2_XML: &str = r#"<PathOfBuilding2><Build level="40" targetVersion="0_1" className="Witch"/>
<Tree activeSpec="1"><Spec treeVersion="1_0" classId="3"/></Tree></PathOfBuilding2>"#;

/// The saved `PoE` 2 build of the tests.
const POE2_BUILD: &str = "Poe2 build";

const BUILD_ONLY: DirtyDocument = DirtyDocument {
    tool: ToolId::Builds,
    name: None,
};

const ATLAS_ONLY: DirtyDocument = DirtyDocument {
    tool: ToolId::Atlas,
    name: None,
};

/// Writes `xml` as the saved build `name` and returns its file.
fn write_saved_build(
    session: &Entity<SessionController>,
    name: &str,
    xml: &str,
    visual: &VisualTestContext,
) -> PathBuf {
    let dir = session.read_with(visual, |s, _| s.build_session().library().builds_dir());
    let file = dir.join(format!("{name}.xml"));
    assert!(std::fs::create_dir_all(&dir).is_ok());
    assert!(std::fs::write(&file, xml).is_ok());
    file
}

/// Opens the saved build `name` from the Builds home page, as a double click on its row does.
fn open_saved_build(app: &Entity<DesktopApp>, name: &str, visual: &mut VisualTestContext) {
    app.update_in(visual, |app, window, cx| {
        app.open_builds_home(None, window, cx);
    });
    settle(visual);
    let home = app.read_with(visual, |app, _| app.builds_home());
    assert!(home.is_some(), "the Builds home page opens");
    if let Some(home) = home {
        home.update(visual, |home, cx| {
            home.open_row(row(EntryKind::Document, name), cx);
        });
    }
    settle(visual);
}

/// Gives the build an unsaved change.
fn edit_notes(session: &Entity<SessionController>, visual: &mut VisualTestContext) {
    session.update(visual, |s, cx| {
        s.run_edit(|session| session.update_notes("Unsaved".to_owned()), cx);
    });
    settle(visual);
    assert!(session.read_with(visual, |s, _| s.has_unsaved_work()));
}

/// Imports `xml` as a build code with `target`.
fn import_code_to(
    app: &Entity<DesktopApp>,
    xml: &str,
    target: ImportTarget,
    visual: &mut VisualTestContext,
) {
    let code = encode_share_code(xml);
    assert!(code.is_ok(), "{code:?}");
    let code = code.unwrap_or_default();
    app.update(visual, |app, cx| {
        app.request_import(
            ImportRequest {
                code,
                target,
                import_link: None,
            },
            cx,
        );
    });
    settle(visual);
}

/// Imports `xml` as a build code to a new build.
fn import_code(app: &Entity<DesktopApp>, xml: &str, visual: &mut VisualTestContext) {
    import_code_to(app, xml, ImportTarget::New, visual);
}

/// Asserts that the window shows a new clean atlas tree of `game` with no points spent.
fn assert_new_tree(
    app: &Entity<DesktopApp>,
    session: &Entity<SessionController>,
    game: Game,
    visual: &VisualTestContext,
) {
    assert_eq!(active_game(session, visual), game);
    let tree = snapshot(app, visual);
    assert_eq!(tree.tree.game, game);
    assert_eq!(tree.points.used, 0);
    assert!(!tree.is_dirty);
}

#[gpui::test]
fn a_saved_build_of_the_other_game_guards_every_tool_then_starts_a_tree_of_its_game(
    cx: &mut TestAppContext,
) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("atlas_build_switch_saved", Game::Poe1, cx)
    else {
        return;
    };
    let visual = &mut visual;
    write_saved_build(&session, POE2_BUILD, POE2_XML, visual);
    show_atlas_tree(&app, visual);
    click_node(&app, visual, START_NEIGHBOR_A);
    edit_notes(&session, visual);

    // One prompt lists the build and the atlas tree.
    open_saved_build(&app, POE2_BUILD, visual);
    let both = [BUILD_ONLY, ATLAS_ONLY];
    assert_dirty_guard(&app, &both, visual);

    // Cancel keeps the game, the build, and the dirty atlas tree.
    click(visual, "unsaved-cancel");
    assert_eq!(active_game(&session, visual), Game::Poe1);
    assert!(session.read_with(visual, |s, _| s.has_unsaved_work()));
    let kept = snapshot(&app, visual);
    assert_eq!(kept.tree.game, Game::Poe1);
    assert!(kept.is_dirty);

    // Don't Save opens the build and starts a new atlas tree of its game.
    open_saved_build(&app, POE2_BUILD, visual);
    assert_dirty_guard(&app, &both, visual);
    discard_guard(&app, visual);
    assert_new_tree(&app, &session, Game::Poe2, visual);
    assert!(!session.read_with(visual, |s, _| s.has_unsaved_work()));

    // Save saves the named atlas tree, then opens the build of the other game.
    app.update(visual, |app, cx| app.request_switch_game(Game::Poe1, cx));
    settle(visual);
    assert_new_tree(&app, &session, Game::Poe1, visual);
    save_atlas_as(&app, visual, "Poe1 saved");
    click_node(&app, visual, START_NEIGHBOR_A);
    open_saved_build(&app, POE2_BUILD, visual);
    assert_dirty_guard(
        &app,
        &[DirtyDocument {
            tool: ToolId::Atlas,
            name: Some("Poe1 saved".to_owned()),
        }],
        visual,
    );
    app.update_in(visual, |app, window, cx| {
        app.save_and_complete_guard(window, cx);
    });
    settle(visual);
    assert_new_tree(&app, &session, Game::Poe2, visual);
    let (controller, _) = atlas_parts(&app, visual);
    let saved = controller.read_with(visual, |c, _| {
        c.session().library().load_atlas_tree("Poe1 saved")
    });
    assert!(saved.is_ok_and(|doc| {
        doc.active()
            .is_some_and(|l| l.nodes.contains(&START_NEIGHBOR_A))
    }));
}

#[gpui::test]
fn an_imported_build_of_the_other_game_guards_the_atlas_tree(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("atlas_build_switch_import", Game::Poe1, cx)
    else {
        return;
    };
    let visual = &mut visual;
    let poe2_file = write_saved_build(&session, POE2_BUILD, POE2_XML, visual);
    show_atlas_tree(&app, visual);
    click_node(&app, visual, START_NEIGHBOR_A);

    // A build of the same game replaces only the build, which has no unsaved changes.
    import_code(&app, POE1_XML, visual);
    assert!(!app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    assert_eq!(active_game(&session, visual), Game::Poe1);
    assert!(snapshot(&app, visual).is_dirty);

    // A build file of the other game asks about the changed build and the atlas tree.
    edit_notes(&session, visual);
    let both = [BUILD_ONLY, ATLAS_ONLY];
    app.update(visual, |app, cx| app.request_import_file(poe2_file, cx));
    settle(visual);
    assert_dirty_guard(&app, &both, visual);
    click(visual, "unsaved-cancel");
    assert_eq!(active_game(&session, visual), Game::Poe1);
    assert!(snapshot(&app, visual).is_dirty);

    // A build code of the other game asks too, and Don't Save switches the game.
    import_code(&app, POE2_XML, visual);
    assert_dirty_guard(&app, &both, visual);
    discard_guard(&app, visual);
    assert_new_tree(&app, &session, Game::Poe2, visual);
}

#[gpui::test]
fn dont_save_on_a_game_switch_replaces_a_dirty_tree_of_the_new_game(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("atlas_build_switch_reset", Game::Poe1, cx)
    else {
        return;
    };
    let visual = &mut visual;
    show_atlas_tree(&app, visual);
    click_node(&app, visual, START_NEIGHBOR_A);

    // A session change outside the window switches the game and keeps the dirty atlas tree.
    session.update(visual, |s, cx| s.switch_game(Game::Poe2, cx));
    settle(visual);
    assert_eq!(snapshot(&app, visual).tree.game, Game::Poe1);

    app.update(visual, |app, cx| app.request_switch_game(Game::Poe1, cx));
    settle(visual);
    assert_dirty_guard(&app, &[ATLAS_ONLY], visual);
    discard_guard(&app, visual);
    assert_new_tree(&app, &session, Game::Poe1, visual);
}

#[gpui::test]
fn an_agent_game_switch_starts_a_new_atlas_tree_and_shares_dirty_state(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("atlas_build_switch_agent", Game::Poe1, cx)
    else {
        return;
    };
    let visual = &mut visual;
    show_atlas_tree(&app, visual);

    // An edit in the Atlas tool is visible on BuildSession::atlas_session() for MCP guards.
    assert!(!session.read_with(visual, |s, _| s.build_session().atlas_session().is_dirty()));
    click_node(&app, visual, START_NEIGHBOR_A);
    assert!(session.read_with(visual, |s, _| s.build_session().atlas_session().is_dirty()));

    // After undoing back to clean, an MCP agent import to PoE 2 switches the Atlas tool to PoE 2.
    let (controller, _) = atlas_parts(&app, visual);
    controller.update(visual, crate::atlas::controller::AtlasController::undo);
    settle(visual);
    assert!(!session.read_with(visual, |s, _| s.build_session().atlas_session().is_dirty()));

    let imported = session.read_with(visual, |s, _| s.build_session().import_build(POE2_XML));
    assert!(imported.is_ok(), "{imported:?}");
    app.update_in(visual, |app, window, cx| {
        app.on_agent_change("import_build".to_owned(), Vec::new(), window, cx);
    });
    settle(visual);
    assert_new_tree(&app, &session, Game::Poe2, visual);
}

#[gpui::test]
fn import_to_active_build_of_other_game_guards_only_atlas(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("atlas_build_switch_active_import", Game::Poe1, cx)
    else {
        return;
    };
    let visual = &mut visual;
    session.update(visual, |s, cx| {
        s.save_build("Poe1 build".to_owned(), |_, _| {}, cx);
    });
    settle(visual);
    assert_eq!(
        session.read_with(visual, |s, _| {
            s.build().and_then(|b| b.session.active_build_name.clone())
        }),
        Some("Poe1 build".to_owned())
    );
    show_atlas_tree(&app, visual);

    // With unsaved build changes and a clean Atlas tree, importing to the active build shows no
    // second prompt (the Import tab already confirmed overwriting the build).
    edit_notes(&session, visual);
    import_code_to(&app, POE2_XML, ImportTarget::Active, visual);
    assert!(!app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    assert_new_tree(&app, &session, Game::Poe2, visual);

    // With both the saved build and the Atlas tree dirty, the prompt lists only the Atlas tree.
    app.update(visual, |app, cx| app.request_switch_game(Game::Poe1, cx));
    settle(visual);
    assert_dirty_guard(
        &app,
        &[DirtyDocument {
            tool: ToolId::Builds,
            name: Some("Poe1 build".to_owned()),
        }],
        visual,
    );
    discard_guard(&app, visual);
    assert_new_tree(&app, &session, Game::Poe1, visual);
    session.update(visual, |s, cx| {
        s.save_build("Poe1 build 2".to_owned(), |_, _| {}, cx);
    });
    settle(visual);
    edit_notes(&session, visual);
    click_node(&app, visual, START_NEIGHBOR_A);

    import_code_to(&app, POE2_XML, ImportTarget::Active, visual);
    assert_dirty_guard(&app, &[ATLAS_ONLY], visual);
    click(visual, "unsaved-cancel");
    assert_eq!(active_game(&session, visual), Game::Poe1);
    assert!(snapshot(&app, visual).is_dirty);

    import_code_to(&app, POE2_XML, ImportTarget::Active, visual);
    assert_dirty_guard(&app, &[ATLAS_ONLY], visual);
    discard_guard(&app, visual);
    assert_new_tree(&app, &session, Game::Poe2, visual);
}
