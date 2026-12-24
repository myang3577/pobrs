//! Tests of the place that the tree shows when a build opens.

use gpui::TestAppContext;
use pob_build::ImportTarget;
use pob_core::Game;
use pob_tree_model::geometry::Point;

use super::{Opened, TestResult, camera, open, open_rich, settle};

#[gpui::test]
fn a_node_centered_before_the_tree_draws_stays_centered(cx: &mut TestAppContext) {
    let result = check_a_node_centered_before_the_tree_draws_stays_centered(cx);
    assert!(result.is_ok(), "{result:?}");
}

/// The quick switcher centers a node while another tab shows; the tree places the camera for a new
/// build when it draws, and the node stays centered.
fn check_a_node_centered_before_the_tree_draws_stays_centered(
    cx: &mut TestAppContext,
) -> TestResult {
    let opened = open(cx)?;
    let app = opened.app.clone();
    app.update(opened.cx, |app, cx| {
        app.select_tab(crate::tabs::TabId::Items, cx);
    });
    settle(opened.cx);
    let session = app.read_with(opened.cx, |app, _| app.session().clone());
    session.update(opened.cx, |session, cx| session.new_build(Game::Poe1, cx));
    settle(opened.cx);
    opened
        .tab
        .update(opened.cx, |tab, cx| tab.center_on_node(2, cx));
    app.update(opened.cx, |app, cx| {
        app.select_tab(crate::tabs::TabId::Tree, cx);
    });
    settle(opened.cx);

    let (camera, size, node) = opened.tab.read_with(opened.cx, |tab, _| {
        let node = tab
            .tree
            .as_ref()
            .and_then(|tree| tree.build.graph.node(2))
            .map(|node| node.position);
        (tab.view.camera(), tab.view.size, node)
    });
    let shown = camera.ok_or("no camera")?.project(node.ok_or("no node 2")?);
    assert!(
        (shown.x - size.width / 2.0).abs() < 1e-6,
        "{shown:?} in {size:?}"
    );
    assert!(
        (shown.y - size.height / 2.0).abs() < 1e-6,
        "{shown:?} in {size:?}"
    );
    Ok(())
}

/// A build with `Brute` (node 2), whose file has a camera far from the tree.
const FAR_CAMERA_XML: &str = "<PathOfBuilding><Build targetVersion=\"3_0\" level=\"42\" className=\"Marauder\"/>\
    <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"1,2\"/></Tree>\
    <TreeView zoomLevel=\"9\" zoomX=\"90000\" zoomY=\"90000\"/></PathOfBuilding>";

#[gpui::test]
fn a_build_opens_on_its_passives_and_keeps_its_camera_after_a_game_switch(cx: &mut TestAppContext) {
    let result = check_a_build_opens_on_its_passives_and_keeps_its_camera(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_a_build_opens_on_its_passives_and_keeps_its_camera(cx: &mut TestAppContext) -> TestResult {
    let mut opened = open_rich(Game::Poe1, cx)?;
    opened.session.update(opened.cx, |session, cx| {
        session.import_build(FAR_CAMERA_XML.to_owned(), ImportTarget::New, None, cx);
    });
    settle(opened.cx);
    show_tree(&mut opened);
    let (brute, center) = opened.tab.read_with(opened.cx, |tab, _| {
        let graph = tab.tree.as_ref().map(|tree| &tree.build.graph);
        let brute = graph
            .and_then(|graph| graph.node(2))
            .map(|node| node.position);
        let size = tab.view.size;
        (brute, Point::new(size.width / 2.0, size.height / 2.0))
    });
    let shown = camera(&opened)?.project(brute.ok_or("no node 2")?);
    assert!(shown.distance(center) < 1e-6, "{shown:?} is not {center:?}");

    opened
        .tab
        .update(opened.cx, |tab, _| tab.view.pan(120.0, 40.0));
    settle(opened.cx);
    let panned = camera(&opened)?;
    for game in [Game::Poe2, Game::Poe1] {
        let session = opened.session.clone();
        session.update(opened.cx, |session, cx| session.switch_game(game, cx));
        settle(opened.cx);
    }
    show_tree(&mut opened);
    assert_eq!(camera(&opened)?, panned);
    Ok(())
}

#[gpui::test]
fn a_jump_to_a_passive_of_a_new_build_shows_that_passive(cx: &mut TestAppContext) {
    let result = check_a_jump_to_a_passive_of_a_new_build(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_a_jump_to_a_passive_of_a_new_build(cx: &mut TestAppContext) -> TestResult {
    let mut opened = open_rich(Game::Poe1, cx)?;
    show_tree(&mut opened);
    opened.session.update(opened.cx, |session, cx| {
        session.import_build(FAR_CAMERA_XML.to_owned(), ImportTarget::New, None, cx);
    });
    settle(opened.cx);
    opened
        .tab
        .update(opened.cx, |tab, cx| tab.focus_node(2, cx));
    show_tree(&mut opened);
    let query = opened
        .tab
        .read_with(opened.cx, |tab, _| tab.search.query().to_owned());
    assert_eq!(query, "2", "the new build does not reset the jump");
    Ok(())
}

fn show_tree(opened: &mut Opened<'_>) {
    opened.app.update(opened.cx, |app, cx| {
        app.select_tab(crate::tabs::TabId::Tree, cx);
    });
    settle(opened.cx);
}
