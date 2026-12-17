//! Interaction tests of the Tree tab on the small fixture tree, without art.

use gpui::{
    AppContext, Entity, Modifiers, MouseButton, Pixels, Point as GpuiPoint, ScrollDelta,
    ScrollEvent, TestAppContext, VisualTestContext, point, px,
};
use pob_core::Game;
use pob_fixtures::DesktopFixture;
use pob_tree_model::camera::Camera;
use pob_workbench::Workbench;

use super::TreeTab;
use crate::workbench::WorkbenchStore;

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct Opened<'a> {
    tab: Entity<TreeTab>,
    store: Entity<WorkbenchStore>,
    cx: &'a mut VisualTestContext,
    _fixture: DesktopFixture,
}

fn open(cx: &mut TestAppContext) -> Result<Opened<'_>, Box<dyn std::error::Error>> {
    cx.update(rubigo::init)?;
    cx.update(super::bind_keys);
    let fixture = DesktopFixture::new("tree_tab")?;
    let data = fixture.write_game_data(Game::Poe1, "data")?;
    let workbench = Workbench::new(
        fixture.root().join("builds"),
        fixture.root().join("settings.json"),
    );
    workbench.load_game_data(Game::Poe1, &data)?;
    workbench.new_build(Game::Poe1)?;
    let store = cx.new(|_| WorkbenchStore::from_workbench(workbench));
    let for_tab = store.clone();
    let (tab, cx) = cx.add_window_view(move |_, cx| TreeTab::new(for_tab, cx));
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    Ok(Opened {
        tab,
        store,
        cx,
        _fixture: fixture,
    })
}

fn camera(opened: &Opened<'_>) -> Result<Camera, &'static str> {
    opened
        .tab
        .read_with(opened.cx, |tab, _| tab.view.camera())
        .ok_or("the tab shows no tree")
}

/// The window position of node `id`.
fn node_position(opened: &Opened<'_>, id: u32) -> Result<GpuiPoint<Pixels>, &'static str> {
    opened.tab.read_with(opened.cx, |tab, _| {
        let tree = tab.tree.as_ref().ok_or("the tab shows no tree")?;
        let node = tree.build.graph.node(id).ok_or("no node")?;
        let at = tab.view.camera().ok_or("no camera")?.project(node.position);
        #[expect(clippy::cast_possible_truncation, reason = "test view pixels")]
        let at = point(px(at.x as f32), px(at.y as f32));
        Ok(tab.pointer.origin + at)
    })
}

fn allocated(opened: &Opened<'_>) -> Vec<u32> {
    opened.store.read_with(opened.cx, |store, _| {
        store
            .build()
            .map_or_else(Vec::new, |build| build.allocated_nodes.clone())
    })
}

#[gpui::test]
fn clicking_a_node_allocates_it(cx: &mut TestAppContext) {
    let result = check_clicking_a_node_allocates_it(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_clicking_a_node_allocates_it(cx: &mut TestAppContext) -> TestResult {
    let opened = open(cx)?;
    assert!(!allocated(&opened).contains(&2));
    let at = node_position(&opened, 2)?;
    opened.cx.simulate_click(at, Modifiers::default());
    opened.cx.run_until_parked();
    assert!(allocated(&opened).contains(&2), "{:?}", allocated(&opened));
    // A second click removes it again.
    opened.cx.update(|window, _| window.refresh());
    opened.cx.run_until_parked();
    let at = node_position(&opened, 2)?;
    opened.cx.simulate_click(at, Modifiers::default());
    opened.cx.run_until_parked();
    assert!(!allocated(&opened).contains(&2));
    Ok(())
}

#[gpui::test]
fn hovering_a_node_shows_its_path_and_tooltip(cx: &mut TestAppContext) {
    let result = check_hovering_a_node_shows_its_path_and_tooltip(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_hovering_a_node_shows_its_path_and_tooltip(cx: &mut TestAppContext) -> TestResult {
    let opened = open(cx)?;
    let at = node_position(&opened, 2)?;
    opened
        .cx
        .simulate_mouse_move(at, None, Modifiers::default());
    let (hover, path, length) = opened.tab.read_with(opened.cx, |tab, _| {
        (
            tab.marks.hover,
            tab.marks.path.clone(),
            tab.pointer.hover.as_ref().map(|hover| hover.path_length),
        )
    });
    assert_eq!(hover, Some(2));
    assert_eq!(path, vec![2]);
    assert_eq!(length, Some(1));
    let shown = opened
        .tab
        .update(opened.cx, |tab, cx| tab.render_tooltip(cx).is_some());
    assert!(shown, "the hover shows a tooltip");
    // Off the nodes, the hover and the tooltip go.
    let away = opened.tab.read_with(opened.cx, |tab, _| tab.pointer.origin) + point(px(1.), px(1.));
    opened
        .cx
        .simulate_mouse_move(away, None, Modifiers::default());
    let hover = opened.tab.read_with(opened.cx, |tab, _| tab.marks.hover);
    assert_eq!(hover, None);
    Ok(())
}

#[gpui::test]
fn dragging_pans_the_tree(cx: &mut TestAppContext) {
    let result = check_dragging_pans_the_tree(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_dragging_pans_the_tree(cx: &mut TestAppContext) -> TestResult {
    let opened = open(cx)?;
    let before = camera(&opened)?;
    let nodes = allocated(&opened);
    let from = opened.tab.read_with(opened.cx, |tab, _| tab.pointer.origin) + point(px(5.), px(5.));
    let to = from + point(px(50.), px(20.));
    let cx = &mut *opened.cx;
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    let after = camera(&opened)?;
    assert!((after.offset.x - before.offset.x - 50.0).abs() < 1e-6);
    assert!((after.offset.y - before.offset.y - 20.0).abs() < 1e-6);
    assert!((after.scale - before.scale).abs() < f64::EPSILON);
    assert_eq!(allocated(&opened), nodes, "a drag allocates nothing");
    Ok(())
}

#[gpui::test]
fn the_wheel_and_the_keys_zoom(cx: &mut TestAppContext) {
    let result = check_the_wheel_and_the_keys_zoom(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_the_wheel_and_the_keys_zoom(cx: &mut TestAppContext) -> TestResult {
    let opened = open(cx)?;
    let before = camera(&opened)?;
    let at = opened.tab.read_with(opened.cx, |tab, _| tab.pointer.origin) + point(px(40.), px(40.));
    opened
        .cx
        .simulate_mouse_move(at, None, Modifiers::default());
    opened.cx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), px(-100.))),
        ..ScrollEvent::default()
    });
    // A wheel move toward the user zooms out. The small fixture tree fits at the largest zoom.
    let wheeled = camera(&opened)?;
    assert!(wheeled.scale < before.scale);
    let focus = opened
        .tab
        .read_with(opened.cx, |tab, _| tab.focus_handle.clone());
    opened.cx.update(|window, cx| window.focus(&focus, cx));
    opened.cx.simulate_keystrokes("-");
    let keyed = camera(&opened)?;
    assert!((wheeled.scale / keyed.scale - 1.25).abs() < 1e-9);
    opened.cx.simulate_keystrokes("0");
    let reset = camera(&opened)?;
    assert_eq!(
        Some(reset),
        opened.tab.read_with(opened.cx, |tab, _| tab.view.fit)
    );
    Ok(())
}
