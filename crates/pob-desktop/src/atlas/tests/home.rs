//! The Atlas home page: list, new, open, rename, delete, and Save As of an unnamed atlas tree.

use gpui::TestAppContext;

use super::{
    START_NEIGHBOR_A, atlas_parts, click, click_node, open_atlas_shell, open_home, save_atlas_as,
    settle, snapshot, start_atlas_tree,
};
use crate::actions::{OpenBuildList, Save};
use crate::dialogs::save_as::SaveAsModal;
use crate::home::document_home::DocumentHome;
use crate::rail::ToolId;
use crate::widgets::document_list::{EntryId, EntryKind};

fn row(kind: EntryKind, path: &str) -> EntryId {
    EntryId {
        kind,
        path: path.to_owned(),
    }
}

#[gpui::test]
fn the_home_lists_opens_renames_and_deletes_atlas_trees(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_shell("atlas_home_list", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);
    start_atlas_tree(&app, visual);
    click_node(&app, visual, START_NEIGHBOR_A);
    save_atlas_as(&app, visual, "Mapping");
    assert_eq!(visual.window_title().as_deref(), Some("Mapping · w1"));

    // Mod+O opens the home page, which lists the tree with its columns.
    visual.dispatch_action(OpenBuildList);
    settle(visual);
    let home = app.read_with(visual, |app, _| app.atlas_home());
    let Some(home) = home else {
        unreachable!("the Atlas home page opens");
    };
    assert!(visual.debug_bounds("atlas-list-header").is_some());
    assert!(visual.debug_bounds("atlas-home-back").is_some());
    assert_eq!(
        home.read_with(visual, |h, _| h.visible_paths()),
        ["Mapping"]
    );

    // A new folder, then a rename moves the open tree into it.
    home.update_in(visual, DocumentHome::open_new_folder);
    home.update(visual, |h, cx| h.set_pending_name("League", cx));
    home.update_in(visual, DocumentHome::submit_pending);
    settle(visual);
    home.update_in(visual, |h, window, cx| {
        h.start_row_action(row(EntryKind::Document, "Mapping"), "rename", window, cx);
    });
    home.update(visual, |h, cx| h.set_pending_name("Bossing", cx));
    home.update(visual, |h, cx| h.set_pending_folder("League", cx));
    home.update_in(visual, DocumentHome::submit_pending);
    settle(visual);
    assert_eq!(home.read_with(visual, |h, _| h.visible_paths()), ["League"]);
    assert_eq!(
        snapshot(&app, visual).saved_name.as_deref(),
        Some("League/Bossing")
    );

    // A new tree replaces the open one; opening the saved one from the list loads it.
    click(visual, "atlas-new");
    assert_eq!(snapshot(&app, visual).saved_name, None);
    let home = open_home(&app, visual);
    home.update(visual, |h, cx| {
        h.open_row(row(EntryKind::Folder, "League"), cx);
    });
    home.update(visual, |h, cx| {
        h.open_row(row(EntryKind::Document, "League/Bossing"), cx);
    });
    settle(visual);
    assert!(app.read_with(visual, |app, cx| !app.is_tool_home_open(ToolId::Atlas, cx)));
    let opened = snapshot(&app, visual);
    assert_eq!(opened.saved_name.as_deref(), Some("League/Bossing"));
    assert_eq!(opened.points.used, 1);

    // Deleting the folder of the open tree leaves it unnamed and dirty.
    let home = open_home(&app, visual);
    home.update(visual, |h, cx| h.navigate_breadcrumb(String::new(), cx));
    home.update_in(visual, |h, window, cx| {
        h.start_row_action(row(EntryKind::Folder, "League"), "delete", window, cx);
    });
    home.update_in(visual, DocumentHome::submit_pending);
    settle(visual);
    assert!(home.read_with(visual, |h, _| h.visible_paths().is_empty()));
    let deleted = snapshot(&app, visual);
    assert_eq!(deleted.saved_name, None);
    assert!(deleted.is_dirty);
}

#[gpui::test]
fn save_names_an_unnamed_atlas_tree_with_save_as(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_shell("atlas_home_save_as", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);
    start_atlas_tree(&app, visual);
    click_node(&app, visual, START_NEIGHBOR_A);

    visual.dispatch_action(Save);
    settle(visual);
    let modal = app.read_with(visual, |app, _| app.save_as_modal());
    let Some(modal) = modal else {
        unreachable!("Save opens Save As for an unnamed atlas tree");
    };
    assert!(modal.read_with(visual, |m, _| m.is_loaded()));
    modal.update(visual, |m, cx| m.set_name("Delve", cx));
    modal.update(visual, SaveAsModal::submit_save);
    settle(visual);
    assert!(!app.read_with(visual, |app, _| app.is_save_as_open()));
    let saved = snapshot(&app, visual);
    assert_eq!(saved.saved_name.as_deref(), Some("Delve"));
    assert!(!saved.is_dirty);
    assert_eq!(visual.window_title().as_deref(), Some("Delve · w1"));

    // A named tree saves in place.
    click_node(&app, visual, START_NEIGHBOR_A);
    assert!(snapshot(&app, visual).is_dirty);
    click(visual, "atlas-save");
    assert!(!snapshot(&app, visual).is_dirty);
    let (controller, _) = atlas_parts(&app, visual);
    let listed = controller.read_with(visual, |c, _| c.session().library().list_atlas_trees());
    assert_eq!(listed.map(|list| list.trees.len()).ok(), Some(1));
}
