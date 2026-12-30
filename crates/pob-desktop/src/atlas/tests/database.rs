//! The button of the Database page that shows an Atlas passive on the tree.

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_core::Game;

use super::poe2::POE2_BREACH_NODE;
use super::{
    START_NEIGHBOR_A, atlas_parts, click, open_game_window, open_home, settle, show_atlas_tree,
    snapshot,
};
use crate::DesktopApp;
use crate::atlas::workspace::AtlasWorkspace;
use crate::rail::ToolId;

/// Opens the first Atlas passive that `search` finds in the database, and shows it on the Atlas.
fn show(search: &str, visual: &mut VisualTestContext) {
    click(visual, "rail-item-database");
    // The search has the focus, and a click on the rail empties it.
    click(visual, "rail-item-database");
    visual.simulate_input(search);
    settle(visual);
    click(visual, "database-result-Atlas-0");
    click(visual, "database-show-on-atlas");
}

/// Checks that the Atlas shows, with `node` as the current match in the middle of the view.
fn check_shown(app: &Entity<DesktopApp>, node: u32, visual: &VisualTestContext) {
    app.read_with(visual, |app, _| {
        assert_eq!(app.active_tool(), Some(ToolId::Atlas));
        assert!(!app.is_tool_home_open(ToolId::Atlas));
    });
    let (_, workspace) = atlas_parts(app, visual);
    let offset = workspace.read_with(visual, |workspace: &AtlasWorkspace, cx| {
        assert_eq!(workspace.search.current, Some(node));
        assert!(workspace.search.matches.contains(&node));
        let canvas = workspace.canvas()?.read(cx);
        let position = canvas.data().graph().node(node)?.position;
        let (place, size) = (canvas.camera()?.project(position), canvas.view_size());
        Some((place.x - size.width / 2.0, place.y - size.height / 2.0))
    });
    assert!(
        offset.is_some_and(|(x, y)| x.abs() < 1.0 && y.abs() < 1.0),
        "{node} is off the middle by {offset:?}"
    );
}

#[gpui::test]
fn the_database_shows_a_passive_on_the_atlas_of_the_game(cx: &mut TestAppContext) {
    for (label, game, search, node) in [
        (
            "atlas_database_poe1",
            Game::Poe1,
            "outside entities",
            super::CHOICE_NODE,
        ),
        (
            "atlas_database_poe2",
            Game::Poe2,
            "wombgift quantity",
            POE2_BREACH_NODE,
        ),
    ] {
        let Some((_fixture, (app, _, mut visual))) = open_game_window(label, game, cx) else {
            return;
        };
        let visual = &mut visual;
        let before = snapshot(&app, visual);
        // The canvas has no size before its first frame.
        show(search, visual);
        check_shown(&app, node, visual);
        assert_eq!(snapshot(&app, visual), before, "the plan stays as it is");
    }
}

#[gpui::test]
fn the_database_shows_another_passive_from_the_atlas_home_page(cx: &mut TestAppContext) {
    let Some((_fixture, (app, _, mut visual))) =
        open_game_window("atlas_database_home", Game::Poe1, cx)
    else {
        return;
    };
    let visual = &mut visual;
    show_atlas_tree(&app, visual);
    super::click_node(&app, visual, START_NEIGHBOR_A);
    let before = snapshot(&app, visual);
    show("thorough exploration", visual);
    check_shown(&app, 63_753, visual);
    open_home(&app, visual);
    show("outside entities", visual);
    check_shown(&app, super::CHOICE_NODE, visual);
    assert_eq!(snapshot(&app, visual), before, "the plan stays as it is");
}
