//! GPUI tests for `PoE` 2 Atlas trees: per-tree pills, subtree allocation, grouped totals,
//! game switching with the unsaved-changes guard, and Atlas home filtering and game badges.

use gpui::TestAppContext;
use pob_core::Game;

use super::{
    START_NEIGHBOR_A, active_game, assert_dirty_guard, atlas_parts, click, click_node,
    discard_guard, open_game_window, open_home, row, save_atlas_as, settle, show_atlas_tree,
    snapshot,
};
use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::home::document_home::DocumentHome;
use crate::rail::ToolId;
use crate::widgets::document_list::{BadgeTone, DocumentRow, EntryKind};

/// Start node of the `PoE` 2 Core Atlas tree.
pub(super) const POE2_CORE_START: u32 = 25_703;
/// Start node of the `PoE` 2 Breach sub-tree.
pub(super) const POE2_BREACH_START: u32 = 5477;
/// Core neighbor (`Fellow Outcasts`, 1 point).
pub(super) const POE2_CORE_NODE: u32 = 1963;
/// Breach neighbor (`Wombgift Quantity`, 1 point).
pub(super) const POE2_BREACH_NODE: u32 = 1686;
/// Ritual neighbor (`Increased Tribute`, 1 point).
pub(super) const POE2_RITUAL_NODE: u32 = 5933;
/// Free-allocate Core node (`Greater Gifts`, 0 points).
pub(super) const POE2_FREE_NODE: u32 = 1948;

#[gpui::test]
fn pills_fit_their_trees_and_fit_all_resets_focus(cx: &mut TestAppContext) {
    let Some((_fixture, (app, _, mut visual))) =
        open_game_window("atlas_poe2_pills", Game::Poe2, cx)
    else {
        return;
    };
    let visual = &mut visual;
    show_atlas_tree(&app, visual);
    let (_, workspace) = atlas_parts(&app, visual);

    for selector in [
        "atlas-pill-core",
        "atlas-pill-breach",
        "atlas-pill-expedition",
        "atlas-pill-delirium",
        "atlas-pill-ritual",
        "atlas-pill-abyss",
        "atlas-pill-incursion",
    ] {
        assert!(
            visual.debug_bounds(selector).is_some(),
            "missing pill {selector}"
        );
    }
    assert_eq!(workspace.read_with(visual, |w, _| w.focused_tree()), None);

    click(visual, "atlas-pill-breach");
    assert_eq!(
        workspace.read_with(visual, |w, _| w.focused_tree()),
        Some(POE2_BREACH_START)
    );

    click(visual, "atlas-pill-core");
    assert_eq!(
        workspace.read_with(visual, |w, _| w.focused_tree()),
        Some(POE2_CORE_START)
    );

    click(visual, "atlas-fit");
    assert_eq!(workspace.read_with(visual, |w, _| w.focused_tree()), None);
}

#[gpui::test]
fn allocating_in_subtrees_and_free_nodes_updates_pills_and_grouped_totals(cx: &mut TestAppContext) {
    let Some((_fixture, (app, _, mut visual))) =
        open_game_window("atlas_poe2_allocate", Game::Poe2, cx)
    else {
        return;
    };
    let visual = &mut visual;
    show_atlas_tree(&app, visual);

    click_node(&app, visual, POE2_CORE_NODE);
    click_node(&app, visual, POE2_BREACH_NODE);
    click_node(&app, visual, POE2_RITUAL_NODE);
    let before_free = snapshot(&app, visual);
    assert_eq!(before_free.points.used, 3);
    assert_eq!(before_free.points.budget, 269);

    // Allocating a free node allocates its path of paid nodes plus the free node itself (cost 0).
    click_node(&app, visual, POE2_FREE_NODE);
    let allocated = snapshot(&app, visual);
    let active_nodes = allocated
        .tree
        .active()
        .map_or(0, |loadout| loadout.nodes.len());
    assert_eq!(
        allocated.points.used + 1,
        active_nodes,
        "free node {POE2_FREE_NODE} is allocated and costs zero points"
    );
    assert_eq!(allocated.points.budget, 269);
    let used_for = |id: Option<&str>| {
        allocated
            .tree_points
            .iter()
            .find(|entry| entry.subtree_id.as_deref() == id)
            .map(|entry| (entry.points.used, entry.points.budget))
    };
    assert_eq!(used_for(None), Some((allocated.points.used - 2, 75)));
    assert_eq!(used_for(Some("Breach")), Some((1, 32)));
    assert_eq!(used_for(Some("Ritual")), Some((1, 36)));
    assert_eq!(used_for(Some("Abyss")), Some((0, 35)));

    assert!(visual.debug_bounds("atlas-total-group-core").is_some());
    assert!(visual.debug_bounds("atlas-total-group-breach").is_some());
    assert!(visual.debug_bounds("atlas-total-group-ritual").is_some());
    assert!(visual.debug_bounds("atlas-total-group-abyss").is_none());

    // Refunding the Breach node clears its points and removes its group from Totals.
    click_node(&app, visual, POE2_BREACH_NODE);
    let refunded = snapshot(&app, visual);
    assert_eq!(refunded.points.used, allocated.points.used - 1);
    assert!(visual.debug_bounds("atlas-total-group-breach").is_none());
}

#[gpui::test]
fn game_switch_guards_dirty_atlas_tree_and_starts_new_tree_of_other_game(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("atlas_poe2_switch", Game::Poe2, cx)
    else {
        return;
    };
    let visual = &mut visual;
    show_atlas_tree(&app, visual);
    click_node(&app, visual, POE2_BREACH_NODE);
    assert!(snapshot(&app, visual).is_dirty);

    // Switching game while Atlas is dirty asks before replacing the tree.
    app.update(visual, |app, cx| app.request_switch_game(Game::Poe1, cx));
    settle(visual);
    assert_dirty_guard(
        &app,
        &[DirtyDocument {
            tool: ToolId::Atlas,
            name: None,
        }],
        visual,
    );

    // Cancel preserves PoE 2 and the dirty tree.
    click(visual, "unsaved-cancel");
    assert_eq!(active_game(&session, visual), Game::Poe2);
    assert_eq!(snapshot(&app, visual).tree.game, Game::Poe2);
    assert_eq!(snapshot(&app, visual).points.used, 1);

    // Don't Save switches to PoE 1 and starts a fresh clean PoE 1 tree.
    app.update(visual, |app, cx| app.request_switch_game(Game::Poe1, cx));
    settle(visual);
    discard_guard(&app, visual);
    assert_eq!(active_game(&session, visual), Game::Poe1);
    let poe1 = snapshot(&app, visual);
    assert_eq!(poe1.tree.game, Game::Poe1);
    assert_eq!(poe1.points.budget, 150);
    assert!(!poe1.is_dirty);
    assert!(visual.debug_bounds("atlas-tree-pills").is_none());
    assert!(visual.debug_bounds("atlas-variant-select").is_some());

    // Save in the guard saves the named PoE 1 tree before switching back to PoE 2.
    save_atlas_as(&app, visual, "Poe1Saved");
    click_node(&app, visual, START_NEIGHBOR_A);
    assert!(snapshot(&app, visual).is_dirty);
    app.update(visual, |app, cx| app.request_switch_game(Game::Poe2, cx));
    settle(visual);
    app.update_in(visual, |app, window, cx| {
        app.save_and_complete_guard(window, cx);
    });
    settle(visual);
    assert_eq!(active_game(&session, visual), Game::Poe2);
    let back_poe2 = snapshot(&app, visual);
    assert_eq!(back_poe2.tree.game, Game::Poe2);
    assert_eq!(back_poe2.points.used, 0);
    assert_eq!(back_poe2.points.budget, 269);
    assert!(!back_poe2.is_dirty);
    let (controller, _) = atlas_parts(&app, visual);
    let saved = controller.read_with(visual, |c, _| {
        c.session().library().load_atlas_tree("Poe1Saved")
    });
    assert!(saved.is_ok_and(|doc| {
        doc.active()
            .is_some_and(|l| l.nodes.contains(&START_NEIGHBOR_A))
    }));
}

#[gpui::test]
fn home_shows_game_badges_filters_by_game_and_switches_game_on_open(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("atlas_poe2_home", Game::Poe2, cx)
    else {
        return;
    };
    let visual = &mut visual;
    show_atlas_tree(&app, visual);

    // Save a PoE 2 tree with a Breach node + a free node (exact points exclude the free node).
    click_node(&app, visual, POE2_BREACH_NODE);
    click_node(&app, visual, POE2_FREE_NODE);
    let poe2_snap = snapshot(&app, visual);
    let expected_poe2_used = poe2_snap.points.used;
    let poe2_node_count = poe2_snap
        .tree
        .active()
        .map_or(0, |loadout| loadout.nodes.len());
    assert_eq!(expected_poe2_used + 1, poe2_node_count);
    save_atlas_as(&app, visual, "Waystone push");

    // Switch to PoE 1 and save a PoE 1 tree with 1 node (points should be 1 / 150).
    app.update(visual, |app, cx| app.request_switch_game(Game::Poe1, cx));
    settle(visual);
    click_node(&app, visual, START_NEIGHBOR_A);
    save_atlas_as(&app, visual, "League start");

    let home = open_home(&app, visual);
    assert!(visual.debug_bounds("atlas-list-header").is_some());
    assert!(visual.debug_bounds("atlas-home-game-filter").is_some());

    let rows = home.read_with(visual, |h, _| h.rows());
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].path, "League start");
    let badge = |row: &DocumentRow| row.badge.as_ref().map(|b| (b.text.to_string(), b.tone));
    assert_eq!(
        badge(&rows[0]),
        Some(("PoE 1".to_owned(), BadgeTone::Muted))
    );
    assert_eq!(rows[0].details[0].as_ref(), "3.30");
    assert_eq!(rows[0].details[1].as_ref(), "1 / 150");
    assert_eq!(rows[1].path, "Waystone push");
    assert_eq!(badge(&rows[1]), Some(("PoE 2".to_owned(), BadgeTone::Blue)));
    assert_eq!(rows[1].details[0].as_ref(), "1.0");
    assert_eq!(
        rows[1].details[1].as_ref(),
        format!("{expected_poe2_used} / 269")
    );

    // Filter to PoE 2 only, then PoE 1 only, then All games.
    home.update(visual, |h, cx| h.set_game_filter(Some(Game::Poe2), cx));
    settle(visual);
    assert_eq!(
        home.read_with(visual, |h, _| h.visible_paths()),
        ["Waystone push"]
    );
    home.update(visual, |h, cx| h.set_game_filter(Some(Game::Poe1), cx));
    settle(visual);
    assert_eq!(
        home.read_with(visual, |h, _| h.visible_paths()),
        ["League start"]
    );
    home.update(visual, |h, cx| h.set_game_filter(None, cx));
    settle(visual);
    assert_eq!(
        home.read_with(visual, |h, _| h.visible_paths()),
        ["League start", "Waystone push"]
    );

    // Opening the saved PoE 2 tree while the window is on PoE 1 switches the window game to PoE 2.
    assert_eq!(active_game(&session, visual), Game::Poe1);
    home.update(visual, |h, cx| {
        h.open_row(row(EntryKind::Document, "Waystone push"), cx);
    });
    settle(visual);
    assert!(app.read_with(visual, |app, _| !app.is_tool_home_open(ToolId::Atlas)));
    assert_eq!(active_game(&session, visual), Game::Poe2);
    let opened = snapshot(&app, visual);
    assert_eq!(opened.saved_name.as_deref(), Some("Waystone push"));
    assert_eq!(opened.tree.game, Game::Poe2);
    assert_eq!(opened.points.used, expected_poe2_used);
    assert_eq!(opened.points.budget, 269);
}
