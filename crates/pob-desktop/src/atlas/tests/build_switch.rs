//! GPUI tests for builds of the other game: a saved build, a build file, or a build code becomes
//! the open build of its game, and the build and the atlas tree of the present game stay open.

use std::path::PathBuf;

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_build::ImportTarget;
use pob_core::Game;
use pob_core::codec::encode_share_code;

use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::home::document_home::DocumentHome;
use crate::rail::ToolId;
use crate::session::ImportRequest;
use crate::widgets::document_list::EntryKind;
use crate::{DesktopApp, SessionController};

use super::{
    START_NEIGHBOR_A, active_game, assert_dirty_guard, click, click_node, discard_guard,
    edit_notes, open_game_window, row, settle, show_atlas_tree, snapshot, switch_game,
};

const POE1_XML: &str = r#"<PathOfBuilding><Build level="40" targetVersion="3_0" className="Marauder"/>
<Tree activeSpec="1"><Spec treeVersion="3_30" classId="1"/></Tree></PathOfBuilding>"#;

const POE2_XML: &str = r#"<PathOfBuilding2><Build level="40" targetVersion="0_1" className="Witch"/>
<Tree activeSpec="1"><Spec treeVersion="1_0" classId="3"/></Tree></PathOfBuilding2>"#;

/// The saved `PoE` 2 build of the tests.
const POE2_BUILD: &str = "Poe2 build";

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

/// Imports `code` with `target`.
fn import_to(
    app: &Entity<DesktopApp>,
    code: String,
    target: ImportTarget,
    visual: &mut VisualTestContext,
) {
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

/// The build code of `xml`.
fn code(xml: &str) -> String {
    let code = encode_share_code(xml);
    assert!(code.is_ok(), "{code:?}");
    code.unwrap_or_default()
}

fn asks(app: &Entity<DesktopApp>, visual: &VisualTestContext) -> bool {
    app.read_with(visual, |app, _| app.is_unsaved_prompt_open())
}

/// The saved name, the notes, and the level of the shown build.
fn shown_build(
    session: &Entity<SessionController>,
    visual: &VisualTestContext,
) -> Option<(Option<String>, String, u32)> {
    session.read_with(visual, |s, _| {
        let build = s.build()?;
        let name = build.session.active_build_name.clone();
        Some((name, build.notes.clone(), build.level))
    })
}

/// Asserts that the window shows the open build of the active game.
fn assert_build_shows(app: &Entity<DesktopApp>, visual: &VisualTestContext) {
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Builds
    );
    assert!(!app.read_with(visual, |app, _| app.is_builds_home_open()));
}

#[gpui::test]
fn a_saved_build_of_the_other_game_opens_next_to_the_unsaved_work(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("atlas_build_switch_saved", Game::Poe1, cx)
    else {
        return;
    };
    let visual = &mut visual;
    write_saved_build(&session, POE2_BUILD, POE2_XML, visual);
    show_atlas_tree(&app, visual);
    click_node(&app, visual, START_NEIGHBOR_A);
    edit_notes(&session, "PoE 1 draft", visual);

    open_saved_build(&app, POE2_BUILD, visual);
    assert!(!asks(&app, visual));
    assert_eq!(active_game(&session, visual), Game::Poe2);
    assert_build_shows(&app, visual);
    assert_eq!(
        shown_build(&session, visual),
        Some((Some(POE2_BUILD.to_owned()), String::new(), 40))
    );
    let tree = snapshot(&app, visual);
    assert_eq!((tree.tree.game, tree.is_dirty), (Game::Poe2, false));

    switch_game(&app, Game::Poe1, visual);
    let draft = (None, "PoE 1 draft".to_owned(), 1);
    assert_eq!(shown_build(&session, visual), Some(draft));
    assert_eq!(snapshot(&app, visual).points.used, 1);
    assert!(snapshot(&app, visual).is_dirty);
}

#[gpui::test]
fn an_open_asks_only_about_the_open_build_of_its_game(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("atlas_build_switch_guard", Game::Poe2, cx)
    else {
        return;
    };
    let visual = &mut visual;
    let poe2_file = write_saved_build(&session, POE2_BUILD, POE2_XML, visual);
    edit_notes(&session, "PoE 2 draft", visual);
    switch_game(&app, Game::Poe1, visual);
    edit_notes(&session, "PoE 1 draft", visual);
    let poe2_draft = [DirtyDocument {
        game: Game::Poe2,
        tool: ToolId::Builds,
        name: None,
    }];

    // Each way to open a build asks about the PoE 2 build, and Cancel changes nothing.
    open_saved_build(&app, POE2_BUILD, visual);
    assert_dirty_guard(&app, &poe2_draft, visual);
    click(visual, "unsaved-cancel");
    app.update(visual, |app, cx| app.request_import_file(poe2_file, cx));
    settle(visual);
    assert_dirty_guard(&app, &poe2_draft, visual);
    click(visual, "unsaved-cancel");
    import_to(&app, code(POE2_XML), ImportTarget::Active, visual);
    assert_dirty_guard(&app, &poe2_draft, visual);
    click(visual, "unsaved-cancel");
    let poe1_draft = (None, "PoE 1 draft".to_owned(), 1);
    assert_eq!(shown_build(&session, visual), Some(poe1_draft.clone()));

    // Don't Save replaces the PoE 2 build only.
    import_to(&app, code(POE2_XML), ImportTarget::New, visual);
    assert_dirty_guard(&app, &poe2_draft, visual);
    discard_guard(&app, visual);
    assert_eq!(active_game(&session, visual), Game::Poe2);
    assert_eq!(
        shown_build(&session, visual),
        Some((None, String::new(), 40))
    );
    assert_build_shows(&app, visual);
    switch_game(&app, Game::Poe1, visual);
    assert_eq!(shown_build(&session, visual), Some(poe1_draft));
}

#[gpui::test]
fn save_names_the_hidden_build_before_an_open_replaces_it(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("atlas_build_switch_save", Game::Poe2, cx)
    else {
        return;
    };
    let visual = &mut visual;
    write_saved_build(&session, POE2_BUILD, POE2_XML, visual);
    edit_notes(&session, "PoE 2 draft", visual);
    switch_game(&app, Game::Poe1, visual);

    open_saved_build(&app, POE2_BUILD, visual);
    click(visual, "unsaved-save");
    let modal = app.read_with(visual, |app, _| app.save_as_modal());
    let Some(modal) = modal else {
        unreachable!("Save As names the PoE 2 build");
    };
    modal.update(visual, |modal, cx| modal.set_name("Draft", cx));
    modal.update(visual, crate::dialogs::save_as::SaveAsModal::submit_save);
    settle(visual);
    let shown = shown_build(&session, visual).and_then(|(name, ..)| name);
    assert_eq!(shown.as_deref(), Some(POE2_BUILD));

    open_saved_build(&app, "Draft", visual);
    assert_eq!(
        shown_build(&session, visual),
        Some((Some("Draft".to_owned()), "PoE 2 draft".to_owned(), 1))
    );
}

#[gpui::test]
fn an_import_that_fails_changes_no_build(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("atlas_build_switch_failed", Game::Poe1, cx)
    else {
        return;
    };
    let visual = &mut visual;
    edit_notes(&session, "PoE 1 draft", visual);
    let shown = shown_build(&session, visual);

    let broken = "<PathOfBuilding2><Build level=".to_owned();
    import_to(&app, broken, ImportTarget::Active, visual);
    assert!(session.read_with(visual, |s, _| s.error().is_some()));
    assert_eq!(active_game(&session, visual), Game::Poe1);
    assert_eq!(shown_build(&session, visual), shown);
    assert!(session.read_with(visual, |s, _| s.is_dirty() && s.kept_build().is_none()));
}

#[gpui::test]
fn an_import_to_the_active_build_leaves_it_when_the_game_differs(cx: &mut TestAppContext) {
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
    edit_notes(&session, "PoE 1 draft", visual);

    // The PoE 2 slot is empty, so nothing asks.
    import_to(&app, code(POE2_XML), ImportTarget::Active, visual);
    assert!(!asks(&app, visual));
    let imported = (None, String::new(), 40);
    assert_eq!(shown_build(&session, visual), Some(imported));
    switch_game(&app, Game::Poe1, visual);
    let name = Some("Poe1 build".to_owned());
    let draft = (name.clone(), "PoE 1 draft".to_owned(), 1);
    assert_eq!(shown_build(&session, visual), Some(draft));

    // The import panel confirmed the overwrite of a build of the same game.
    import_to(&app, code(POE1_XML), ImportTarget::Active, visual);
    assert!(!asks(&app, visual));
    let overwritten = shown_build(&session, visual).map(|(name, _, level)| (name, level));
    assert_eq!(overwritten, Some((name, 40)));
}

#[gpui::test]
fn an_agent_import_of_the_other_game_keeps_the_dirty_atlas_tree(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("atlas_build_switch_agent", Game::Poe1, cx)
    else {
        return;
    };
    let visual = &mut visual;
    show_atlas_tree(&app, visual);
    click_node(&app, visual, START_NEIGHBOR_A);

    let imported = session.read_with(visual, |s, _| s.build_session().import_build(POE2_XML));
    assert!(imported.is_ok(), "{imported:?}");
    app.update_in(visual, |app, window, cx| {
        app.on_agent_change("import_build".to_owned(), Vec::new(), window, cx);
    });
    settle(visual);
    assert_eq!(active_game(&session, visual), Game::Poe2);
    assert!(session.read_with(visual, |s, _| s.has_unsaved_work()));
    let tree = snapshot(&app, visual);
    assert_eq!((tree.tree.game, tree.points.used), (Game::Poe2, 0));

    switch_game(&app, Game::Poe1, visual);
    assert_eq!(snapshot(&app, visual).points.used, 1);
}
