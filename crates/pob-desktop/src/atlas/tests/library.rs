//! The saved atlas trees across windows and game-data loads: the budgets of the Atlas home list,
//! and an atlas tree open in two windows that follows a rename or delete in either.

use gpui::{AppContext, TestAppContext};
use pob_build::atlas::{AtlasTree, AtlasVariant};
use pob_session::Sessions;
use pob_session::assets::AssetStore;
use rubigo::Select;

use super::{
    START_NEIGHBOR_A, click_node, open_home, open_two_windows, row, save_atlas_as, settle,
    snapshot, start_atlas_tree,
};
use crate::atlas::controller::AtlasController;
use crate::home::atlas::AtlasHome;
use crate::home::document_home::DocumentHome;
use crate::rail::ToolId;
use crate::tabs::test_support::{new_fixture, write_atlas_data, write_both_games};
use crate::widgets::document_list::EntryKind;

#[gpui::test]
fn the_points_column_shows_the_budget_once_the_game_data_loads(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("atlas_home_budget") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    write_atlas_data(&data_dir);
    assert!(cx.update(rubigo::init).is_ok());
    let sessions = Sessions::new(fixture.root(), AssetStore::default());
    let mut tree = AtlasTree::new("3_30", AtlasVariant::Standard);
    tree.loadouts[0].nodes.insert(START_NEIGHBOR_A);
    let saved = sessions.library().save_new_atlas_tree("Mapping", &tree);
    assert!(saved.is_ok(), "{saved:?}");

    // At launch the home lists the saved trees before the game data loads.
    let session = sessions.atlas_session();
    let (home, visual) = cx.add_window_view(|window, cx| {
        let controller = cx.new(|cx| AtlasController::new(session, cx));
        let game_select = cx.new(|cx| Select::new("atlas-game", Vec::new(), cx));
        AtlasHome::new(controller, game_select, None, window, cx)
    });
    settle(visual);
    let points = |visual: &mut gpui::VisualTestContext| {
        home.read_with(visual, |home, _| home.rows()[0].details[1].to_string())
    };
    assert_eq!(points(visual), "1");

    sessions.load_game_data(&Ok(data_dir));
    settle(visual);
    assert_eq!(points(visual), "1 / 150");
}

#[gpui::test]
fn every_window_follows_a_save_rename_and_delete_of_an_atlas_tree(cx: &mut TestAppContext) {
    let Some((_fixture, (app1, _, mut v1), (app2, _, mut v2))) =
        open_two_windows("atlas_two_windows", cx)
    else {
        return;
    };

    // The Atlas home page of window 2 lists the tree that window 1 saves.
    app2.update_in(&mut v2, |app, window, cx| {
        app.select_tool(ToolId::Atlas, window, cx);
    });
    settle(&mut v2);
    start_atlas_tree(&app1, &mut v1);
    click_node(&app1, &mut v1, START_NEIGHBOR_A);
    save_atlas_as(&app1, &mut v1, "Mapping");
    cx.run_until_parked();
    let home2 = app2.read_with(&v2, |app, _| app.atlas_home());
    let Some(home2) = home2 else {
        unreachable!("window 2 shows its Atlas home page");
    };
    assert_eq!(home2.read_with(&v2, |h, _| h.visible_paths()), ["Mapping"]);

    // Window 2 opens the tree, and a rename in window 1 renames it in window 2.
    home2.update(&mut v2, |h, cx| {
        h.open_row(row(EntryKind::Document, "Mapping"), cx);
    });
    settle(&mut v2);
    assert_eq!(snapshot(&app2, &v2).saved_name.as_deref(), Some("Mapping"));
    let home1 = open_home(&app1, &mut v1);
    home1.update_in(&mut v1, |h, window, cx| {
        h.start_row_action(row(EntryKind::Document, "Mapping"), "rename", window, cx);
    });
    home1.update(&mut v1, |h, cx| h.set_pending_name("Bossing", cx));
    home1.update_in(&mut v1, DocumentHome::submit_pending);
    cx.run_until_parked();
    let renamed = snapshot(&app2, &v2);
    assert_eq!(renamed.saved_name.as_deref(), Some("Bossing"));
    assert!(!renamed.is_dirty);
    let _ = v2.refresh();
    assert_eq!(v2.window_title().as_deref(), Some("Bossing · w2"));

    // A delete in window 1 leaves the tree of window 2 unnamed and dirty.
    home1.update_in(&mut v1, |h, window, cx| {
        h.start_row_action(row(EntryKind::Document, "Bossing"), "delete", window, cx);
    });
    home1.update_in(&mut v1, DocumentHome::submit_pending);
    cx.run_until_parked();
    let deleted = snapshot(&app2, &v2);
    assert_eq!(deleted.saved_name, None);
    assert!(deleted.is_dirty);
}
