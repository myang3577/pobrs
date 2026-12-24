//! The toolbar, `"..."` menu, keyboard navigation, narrow-window wrap, and camera stability of
//! the atlas tree page.

use gpui::{Entity, Focusable, TestAppContext, VisualTestContext, px, size};
use pob_core::Game;
use pob_tree_model::camera::Camera;

use super::poe2::POE2_BREACH_NODE;
use super::{
    START_NEIGHBOR_A, atlas_parts, click, click_node, more_menu, open_game_window, open_new_tree,
    run_more_menu, select_loadout, settle, show_atlas_tree, snapshot,
};
use crate::atlas::controller::AtlasController;
use crate::atlas::workspace::AtlasWorkspace;
use crate::widgets::context_menu::test_support::run;

fn camera(workspace: &Entity<AtlasWorkspace>, visual: &VisualTestContext) -> Option<Camera> {
    workspace.read_with(visual, |w, cx| w.canvas().and_then(|c| c.read(cx).camera()))
}

fn focus_canvas(workspace: &Entity<AtlasWorkspace>, visual: &mut VisualTestContext) {
    workspace.update_in(visual, |w, window, cx| {
        if let Some(canvas) = w.canvas() {
            window.focus(&canvas.focus_handle(cx), cx);
        }
    });
    settle(visual);
}

#[gpui::test]
fn canvas_keys_zoom_reset_and_escape_search_without_moving_the_view(cx: &mut TestAppContext) {
    let Some((shell, workspace)) = open_new_tree("atlas_toolbar_keys", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);
    focus_canvas(&workspace, visual);

    let fit = camera(&workspace, visual);
    assert!(fit.is_some());

    visual.simulate_keystrokes("+");
    settle(visual);
    let zoomed = camera(&workspace, visual);
    assert!(zoomed.zip(fit).is_some_and(|(z, f)| z.scale > f.scale));

    // Edits, loadout switches, and typing a search must never move the user's view.
    click_node(&app, visual, START_NEIGHBOR_A);
    assert_eq!(camera(&workspace, visual), zoomed);

    run_more_menu(&workspace, "New loadout", visual);
    assert_eq!(camera(&workspace, visual), zoomed);
    select_loadout(&workspace, 0, visual);
    assert_eq!(camera(&workspace, visual), zoomed);

    visual.simulate_keystrokes("secondary-f");
    visual.simulate_input("shrine");
    settle(visual);
    assert_eq!(camera(&workspace, visual), zoomed);
    assert!(visual.debug_bounds("tree-search-count").is_some());

    // Escape in the search field clears the search and gives the keys back to the canvas.
    visual.simulate_keystrokes("escape");
    settle(visual);
    assert_eq!(camera(&workspace, visual), zoomed);
    assert!(visual.debug_bounds("tree-search-count").is_none());

    // `-` zooms back out, and `0` resets to the fit.
    visual.simulate_keystrokes("-");
    settle(visual);
    let back = camera(&workspace, visual);
    assert!(
        back.zip(fit)
            .is_some_and(|(b, f)| (b.scale - f.scale).abs() < 1e-9)
    );

    visual.simulate_keystrokes("+");
    settle(visual);
    assert_ne!(camera(&workspace, visual), fit);
    visual.simulate_keystrokes("0");
    settle(visual);
    assert_eq!(camera(&workspace, visual), fit);
}

#[gpui::test]
fn the_open_menu_acts_on_the_loadout_that_an_undo_opened(cx: &mut TestAppContext) {
    let Some((shell, workspace)) = open_new_tree("atlas_menu_undo", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);
    run_more_menu(&workspace, "New loadout", visual);
    select_loadout(&workspace, 0, visual);
    let names: Vec<String> = snapshot(&app, visual)
        .tree
        .loadouts
        .iter()
        .map(|loadout| loadout.name.clone())
        .collect();
    assert_eq!(names.len(), 2);

    let menu = more_menu(&workspace, visual);
    let (controller, _) = atlas_parts(&app, visual);
    controller.update(visual, AtlasController::undo);
    settle(visual);
    assert_eq!(snapshot(&app, visual).tree.active_loadout, 1);

    assert!(run(&menu, "Rename loadout…", visual).is_ok());
    let name = workspace.read_with(visual, AtlasWorkspace::rename_text);
    assert_eq!(name.as_ref(), names.last());
    workspace.update(visual, AtlasWorkspace::close_dialog);

    assert!(run(&menu, "Delete loadout", visual).is_ok());
    settle(visual);
    let left = snapshot(&app, visual).tree.loadouts;
    assert_eq!(left.len(), 1);
    assert_eq!(left.first().map(|loadout| &loadout.name), names.first());
}

#[gpui::test]
fn the_toolbar_fits_a_narrow_window_in_both_games(cx: &mut TestAppContext) {
    for (label, game, node) in [
        ("atlas_narrow_poe1", Game::Poe1, START_NEIGHBOR_A),
        ("atlas_narrow_poe2", Game::Poe2, POE2_BREACH_NODE),
    ] {
        let Some((_fixture, (app, _, mut visual))) = open_game_window(label, game, cx) else {
            return;
        };
        let visual = &mut visual;
        show_atlas_tree(&app, visual);
        let (_, workspace) = atlas_parts(&app, visual);
        click_node(&app, visual, node);
        run_more_menu(&workspace, "New loadout", visual);
        assert_eq!(snapshot(&app, visual).tree.loadouts.len(), 2);

        visual.simulate_resize(size(px(1000.), px(700.)));
        settle(visual);

        let toolbar = visual.debug_bounds("atlas-toolbar");
        assert!(toolbar.is_some(), "{label}: toolbar must render");
        let Some(toolbar) = toolbar else {
            continue;
        };
        for control in [
            "atlas-loadout-select",
            "atlas-points",
            "tree-search",
            "atlas-panel-toggle",
            "atlas-more",
        ] {
            let bounds = visual.debug_bounds(control);
            assert!(bounds.is_some(), "{label}: missing {control}");
            if let Some(bounds) = bounds {
                assert!(bounds.right() <= px(1000.), "{label} {control}: {bounds:?}");
                assert!(
                    bounds.bottom() <= toolbar.bottom(),
                    "{label} {control}: {bounds:?}"
                );
            }
        }
        let panel = visual.debug_bounds("atlas-sidebar");
        assert!(panel.is_some(), "{label}: panel must render");
        if let Some(panel) = panel {
            assert!(panel.top() >= toolbar.bottom(), "{label}: panel under bar");
        }
        // Opening the "..." menu from the toolbar works at the narrow size too.
        click(visual, "atlas-more");
        assert!(visual.debug_bounds("atlas-toolbar").is_some());
    }
}
