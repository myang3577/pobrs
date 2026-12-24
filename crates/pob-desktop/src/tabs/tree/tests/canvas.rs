//! Canvas interaction tests of the Tree tab on the small fixture tree, without art.

use gpui::{
    Modifiers, MouseButton, MouseExitEvent, PinchEvent, Pixels, ScrollDelta, ScrollEvent,
    TestAppContext, point, px,
};
use pob_core::Game;
use pob_fixtures::{DesktopFixture, desktop_game_data, desktop_tree};
use pob_tree_model::camera::{Camera, MAX_SCALE, MIN_SCALE};
use pob_tree_model::geometry::Point;

use super::{
    Opened, TestResult, allocated, camera, hover_node, make_session, node_position, open,
    open_rich, settle,
};
use crate::app::DesktopApp;
use crate::tabs::tree::overlay::tooltip::NodeTooltip;
use crate::tabs::tree::{TreeTab, bind_keys};

/// A point of the canvas that the floating tools do not cover, from its top left corner.
const BELOW_TOOLS: gpui::Point<Pixels> = point(px(240.), px(240.));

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
    let shown = opened.cx.update(|window, cx| {
        opened
            .tab
            .update(cx, |tab, cx| tab.render_tooltip(window, cx).is_some())
    });
    assert!(shown, "the hover shows a tooltip");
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
    let panning = |opened: &Opened<'_>| {
        opened
            .tab
            .read_with(&*opened.cx, |tab, _| tab.pointer.is_panning())
    };
    opened
        .cx
        .simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    assert!(!panning(&opened), "a press alone keeps the open hand");
    opened
        .cx
        .simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    assert!(panning(&opened), "a drag shows the closed hand");
    opened
        .cx
        .simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    assert!(!panning(&opened));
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
    let at = opened.tab.read_with(opened.cx, |tab, _| tab.pointer.origin) + BELOW_TOOLS;
    opened
        .cx
        .simulate_mouse_move(at, None, Modifiers::default());
    opened.cx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), px(-100.))),
        ..ScrollEvent::default()
    });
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

#[gpui::test]
fn shift_wheel_and_shift_page_keys_zoom_three_steps(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let opened = open(cx)?;
        let focus = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.focus_handle.clone());
        opened.cx.update(|window, cx| window.focus(&focus, cx));

        let fit = camera(&opened)?;
        opened.cx.simulate_keystrokes("shift-pagedown");
        let fast_out = camera(&opened)?;
        assert!((fit.scale / fast_out.scale - 1.25_f64.powi(3)).abs() < 1e-9);

        opened.cx.simulate_keystrokes("shift-pageup");
        let fast_in = camera(&opened)?;
        assert!((fast_in.scale / fast_out.scale - 1.25_f64.powi(3)).abs() < 1e-9);

        // Shift+wheel zooms 3 steps (cubed factor of normal wheel).
        let at = opened.tab.read_with(opened.cx, |tab, _| tab.pointer.origin) + BELOW_TOOLS;
        opened.cx.simulate_mouse_move(at, None, Modifiers::none());
        let base = camera(&opened)?;
        opened.cx.simulate_event(ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(point(px(0.), px(-100.))),
            ..ScrollEvent::default()
        });
        let single_ratio = camera(&opened)?.scale / base.scale;

        opened.cx.simulate_keystrokes("0");
        let reset = camera(&opened)?;
        opened.cx.simulate_event(ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(point(px(0.), px(-100.))),
            modifiers: Modifiers::shift(),
            ..ScrollEvent::default()
        });
        let shifted_ratio = camera(&opened)?.scale / reset.scale;
        assert!((shifted_ratio - single_ratio.powi(3)).abs() < 1e-9);
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn a_pinch_zooms_at_its_center(cx: &mut TestAppContext) {
    let result = check_a_pinch_zooms_at_its_center(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_a_pinch_zooms_at_its_center(cx: &mut TestAppContext) -> TestResult {
    let mut opened = open(cx)?;
    let offset = point(px(120.), px(90.));
    let at = opened.tab.read_with(opened.cx, |tab, _| tab.pointer.origin) + offset;
    let view_at = Point::new(f64::from(offset.x), f64::from(offset.y));
    opened
        .cx
        .simulate_mouse_move(at, None, Modifiers::default());
    let pinch =
        |opened: &mut Opened<'_>, delta: f32| -> Result<Camera, Box<dyn std::error::Error>> {
            let before = camera(opened)?;
            opened.cx.simulate_event(PinchEvent {
                position: at,
                delta,
                ..PinchEvent::default()
            });
            let after = camera(opened)?;
            assert!(
                after.scale.is_finite() && after.offset.x.is_finite() && after.offset.y.is_finite()
            );
            assert!((MIN_SCALE..=MAX_SCALE).contains(&after.scale), "{after:?}");
            let fixed = before.unproject(view_at).distance(after.unproject(view_at));
            assert!(
                fixed < 1e-6,
                "the tree point under the pinch moved by {fixed}"
            );
            Ok(after)
        };
    let start = camera(&opened)?;
    let out = pinch(&mut opened, -0.2)?;
    assert!(
        (out.scale / start.scale - 0.8).abs() < 1e-6,
        "{start:?} {out:?}"
    );
    let back = pinch(&mut opened, 0.25)?;
    assert!(
        (back.scale / out.scale - 1.25).abs() < 1e-6,
        "{out:?} {back:?}"
    );
    let huge_out = pinch(&mut opened, -50.0)?;
    assert!(huge_out.scale < back.scale);
    let huge_in = pinch(&mut opened, 50.0)?;
    assert!(huge_in.scale > huge_out.scale);
    Ok(())
}

#[gpui::test]
fn switching_games_at_the_same_view_size_recomputes_fit_and_reset_view(cx: &mut TestAppContext) {
    let result = check_switching_games_at_the_same_view_size_recomputes_fit_and_reset_view(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_switching_games_at_the_same_view_size_recomputes_fit_and_reset_view(
    cx: &mut TestAppContext,
) -> TestResult {
    cx.update(rubigo::init)?;
    cx.update(bind_keys);
    let fixture = DesktopFixture::new("tree_tab_switch_game")?;
    let data = fixture.write_game_data(Game::Poe1, "data")?;
    let mut poe2_tree = desktop_tree(Game::Poe2)?;
    for group in &mut poe2_tree.groups {
        group.x = -3000.0;
        group.y = 5000.0;
    }
    fixture.write_game_data_with_tree("data", &poe2_tree, &desktop_game_data(Game::Poe2)?)?;
    let session = make_session(&fixture, &data, &[Game::Poe1, Game::Poe2], Game::Poe1, cx)?;
    let for_tab = session.clone();
    let (tab, visual) = cx.add_window_view(move |window, cx| TreeTab::new(for_tab, window, cx));
    settle(visual);

    let (view_size, poe1_fit) = tab.read_with(visual, |tab, _| (tab.view.size, tab.view.fit));
    let poe1_fit = poe1_fit.ok_or("no PoE 1 fit")?;
    let from = tab.read_with(visual, |tab, _| tab.pointer.origin) + point(px(10.), px(10.));
    let to = from + point(px(40.), px(25.));
    visual.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    assert!(tab.read_with(visual, |tab, _| tab.view.custom.is_some()));

    session.update(visual, |session, cx| session.switch_game(Game::Poe2, cx));
    settle(visual);

    let (same_size, poe2_fit, shown, expected_poe2_fit) = tab.read_with(visual, |tab, _| {
        let expected = tab.tree.as_ref().map(|tree| {
            Camera::fit(
                tree.build.graph.nodes().iter().map(|node| node.position),
                tab.view.size,
                0.0,
            )
        });
        (tab.view.size, tab.view.fit, tab.view.camera(), expected)
    });
    assert_eq!(same_size, view_size);
    let poe2_fit = poe2_fit.ok_or("no PoE 2 fit")?;
    assert_eq!(Some(poe2_fit), expected_poe2_fit);
    assert_ne!(poe2_fit, poe1_fit);
    assert_eq!(shown, Some(poe2_fit));

    let focus = tab.read_with(visual, |tab, _| tab.focus_handle.clone());
    visual.update(|window, cx| window.focus(&focus, cx));
    visual.simulate_keystrokes("-");
    assert_ne!(
        tab.read_with(visual, |tab, _| tab.view.camera()),
        Some(poe2_fit)
    );
    visual.simulate_keystrokes("0");
    assert_eq!(
        tab.read_with(visual, |tab, _| tab.view.camera()),
        Some(poe2_fit)
    );
    Ok(())
}

#[gpui::test]
fn tool_buttons_set_poe2_alloc_mode_and_alt_wheel_zooms_instead(cx: &mut TestAppContext) {
    let result = check_tool_buttons_set_poe2_alloc_mode_and_alt_wheel_zooms_instead(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_tool_buttons_set_poe2_alloc_mode_and_alt_wheel_zooms_instead(
    cx: &mut TestAppContext,
) -> TestResult {
    cx.update(rubigo::init)?;
    cx.update(crate::actions::bind_keys);
    let fixture = DesktopFixture::new("tree_tab_alloc_mode_selector")?;
    let data = fixture.write_game_data(Game::Poe1, "data")?;
    fixture.write_game_data(Game::Poe2, "data")?;
    let session = make_session(&fixture, &data, &[Game::Poe1, Game::Poe2], Game::Poe2, cx)?;
    let for_app = session.clone();
    let (app, visual) = cx.add_window_view(move |window, cx| DesktopApp::new(for_app, window, cx));
    settle(visual);

    let tree = app.read_with(visual, |app, _| app.tree_tab().clone());
    assert!(
        visual.debug_bounds("tree-alloc-mode-selector").is_some(),
        "the PoE 2 tools show the allocation modes"
    );

    // Alt+wheel no longer steps alloc_mode; it zooms like a normal scroll wheel.
    let at = tree.read_with(visual, |tab, _| tab.pointer.origin) + BELOW_TOOLS;
    let before = tree
        .read_with(visual, |tab, _| tab.view.camera())
        .ok_or("no PoE 2 camera")?;
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    visual.simulate_mouse_move(at, None, alt);
    visual.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), px(-100.))),
        modifiers: alt,
        ..ScrollEvent::default()
    });
    let after = tree
        .read_with(visual, |tab, _| tab.view.camera())
        .ok_or("no PoE 2 camera after scroll")?;
    assert!(after.scale < before.scale);
    assert_eq!(app.read_with(visual, |app, _| app.alloc_mode()), 0);
    assert_eq!(tree.read_with(visual, |tab, _| tab.alloc_mode), 0);

    // The buttons of Set 1, Set 2, and Both update TreeTab and DesktopApp.
    for (button, expected) in [
        ("tree-alloc-mode-1", 1),
        ("tree-alloc-mode-2", 2),
        ("tree-alloc-mode-0", 0),
    ] {
        let bounds = visual.debug_bounds(button).ok_or(button)?;
        visual.simulate_click(bounds.center(), Modifiers::none());
        settle(visual);
        assert_eq!(app.read_with(visual, |app, _| app.alloc_mode()), expected);
        assert_eq!(tree.read_with(visual, |tab, _| tab.alloc_mode), expected);
    }

    // PoE 1 has no allocation modes.
    session.update(visual, |session, cx| session.switch_game(Game::Poe1, cx));
    settle(visual);
    assert!(
        visual.debug_bounds("tree-alloc-mode-selector").is_none(),
        "the PoE 1 tools hide the allocation modes"
    );
    Ok(())
}

/// The window sends no move off the canvas when the pointer leaves it; the exit ends the hover.
#[gpui::test]
fn the_hover_ends_when_the_pointer_leaves_the_window(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        hover_node(&mut opened, 2)?;
        let hovered = |opened: &Opened<'_>| {
            opened.tab.read_with(opened.cx, |tab, _| {
                tab.pointer.hover.as_ref().map(|h| h.node)
            })
        };
        assert_eq!(hovered(&opened), Some(2));
        opened.cx.simulate_event(MouseExitEvent {
            position: point(px(-1.), px(-1.)),
            pressed_button: None,
            modifiers: Modifiers::none(),
        });
        settle(opened.cx);
        assert_eq!(hovered(&opened), None);
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn a_node_centered_before_the_tree_draws_stays_centered(cx: &mut TestAppContext) {
    let result = check_a_node_centered_before_the_tree_draws_stays_centered(cx);
    assert!(result.is_ok(), "{result:?}");
}

/// The quick switcher centers a node while another tab shows; a new build restores its saved
/// camera when the tree draws, and the node stays centered.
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
