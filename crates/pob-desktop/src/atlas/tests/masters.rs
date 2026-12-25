//! GPUI tests for the `Masters` tab of the `PoE` 2 sidebar: the tabs, every Master at once,
//! up to four keystone picks of each Master in any rows, undo and redo, Totals, and the round
//! trips through a save and a `pobrs-atlas:` code.

use gpui::{ClipboardItem, Entity, TestAppContext, VisualTestContext, px, size};
use pob_build::atlas::AtlasVariant;
use pob_core::Game;

use super::{
    atlas_parts, click, clipboard_text, open_game_window, open_new_tree, save_atlas_as, settle,
    show_atlas_tree, snapshot,
};
use crate::DesktopApp;
use crate::atlas::controller::AtlasController;

/// The picked keystones of the active loadout, in their saved order.
fn keystones(app: &Entity<DesktopApp>, visual: &VisualTestContext) -> Vec<String> {
    snapshot(app, visual)
        .tree
        .active()
        .map_or_default(|loadout| loadout.master_keystones.iter().cloned().collect())
}

/// Starts a new `PoE` 2 atlas tree, which has no Master keystones.
fn new_poe2_tree(app: &Entity<DesktopApp>, visual: &mut VisualTestContext) {
    let (controller, _) = atlas_parts(app, visual);
    controller.update(visual, |controller, cx| {
        controller.new_tree(Game::Poe2, AtlasVariant::Standard, cx);
    });
    settle(visual);
    assert_eq!(keystones(app, visual), Vec::<String>::new());
}

/// Opens the `Masters` tab and picks four keystones of Doryani, three of them in one row, and one
/// of Hilda.
fn pick_four_of_doryani_and_hilda(app: &Entity<DesktopApp>, visual: &mut VisualTestContext) {
    // The rows of two Masters show without a scroll.
    visual.simulate_resize(size(px(1600.), px(1400.)));
    click(visual, "atlas-tab-masters");
    for selector in [
        "atlas-master-pick-DoryaniKeystone1",
        "atlas-master-pick-DoryaniKeystone2",
        "atlas-master-pick-DoryaniKeystone3",
        "atlas-master-pick-DoryaniKeystone12",
        "atlas-master-pick-HildaKeystone1",
    ] {
        click(visual, selector);
    }
    assert_eq!(snapshot(app, visual).master_points.used, 5);
}

#[gpui::test]
fn masters_tab_picks_any_four_keystones_of_each_master_with_undo(cx: &mut TestAppContext) {
    let Some((_fixture, (app, _, mut visual))) =
        open_game_window("atlas_masters_picks", Game::Poe2, cx)
    else {
        return;
    };
    let visual = &mut visual;
    show_atlas_tree(&app, visual);
    assert!(visual.debug_bounds("atlas-tab-totals").is_some());

    // The tab shows every Master and its keystones, with no Master to choose first.
    // The rows of two Masters show without a scroll.
    visual.simulate_resize(size(px(1600.), px(1400.)));
    click(visual, "atlas-tab-masters");
    for selector in [
        "atlas-master-Doryani",
        "atlas-master-Hilda",
        "atlas-master-Jado",
        "atlas-master-pick-DoryaniKeystone1",
        "atlas-master-pick-HildaKeystone1",
        "atlas-master-pick-JadoKeystone1",
    ] {
        assert!(visual.debug_bounds(selector).is_some(), "{selector}");
    }
    assert!(visual.debug_bounds("atlas-master-none").is_none());

    // Picks of two Masters stay together.
    pick_four_of_doryani_and_hilda(&app, visual);

    // A click on a fifth keystone of a Master does nothing.
    let (controller, _) = atlas_parts(&app, visual);
    click(visual, "atlas-master-pick-DoryaniKeystone6");
    assert_eq!(
        keystones(&app, visual),
        [
            "DoryaniKeystone1",
            "DoryaniKeystone12",
            "DoryaniKeystone2",
            "DoryaniKeystone3",
            "HildaKeystone1",
        ]
    );
    assert_eq!(
        controller.read_with(visual, |controller, _| controller
            .error()
            .map(str::to_owned)),
        None
    );

    // A second click removes a pick, which frees a point for another keystone.
    click(visual, "atlas-master-pick-DoryaniKeystone1");
    assert_eq!(snapshot(&app, visual).master_points.used, 4);
    click(visual, "atlas-master-pick-DoryaniKeystone6");
    assert_eq!(snapshot(&app, visual).master_points.used, 5);

    // Each pick is an undoable edit.
    controller.update(visual, AtlasController::undo);
    settle(visual);
    assert_eq!(snapshot(&app, visual).master_points.used, 4);
    controller.update(visual, AtlasController::undo);
    settle(visual);
    assert!(keystones(&app, visual).contains(&"DoryaniKeystone1".to_owned()));
    controller.update(visual, AtlasController::redo);
    controller.update(visual, AtlasController::redo);
    settle(visual);
    assert_eq!(snapshot(&app, visual).master_points.used, 5);

    // The picked keystones join the Totals, and the picks stay when the tab changes back.
    click(visual, "atlas-tab-totals");
    assert!(
        visual
            .debug_bounds("atlas-master-keystone-DoryaniKeystone6")
            .is_some()
    );
    assert!(
        visual
            .debug_bounds("atlas-total-group-master-Doryani")
            .is_some()
    );
    click(visual, "atlas-tab-masters");
    assert_eq!(snapshot(&app, visual).master_points.used, 5);
}

#[gpui::test]
fn master_picks_round_trip_through_save_and_pobrs_code(cx: &mut TestAppContext) {
    let Some((_fixture, (app, _, mut visual))) =
        open_game_window("atlas_masters_round_trip", Game::Poe2, cx)
    else {
        return;
    };
    let visual = &mut visual;
    show_atlas_tree(&app, visual);
    pick_four_of_doryani_and_hilda(&app, visual);
    let picked = keystones(&app, visual);

    // Save, start a new tree, and open the saved tree again.
    save_atlas_as(&app, visual, "Masters");
    let (controller, _) = atlas_parts(&app, visual);
    new_poe2_tree(&app, visual);
    controller.update(visual, |controller, cx| {
        controller.load(
            "Masters".to_owned(),
            |result, _| assert!(result.is_ok(), "{result:?}"),
            cx,
        );
    });
    settle(visual);
    assert_eq!(keystones(&app, visual), picked);
    assert_eq!(snapshot(&app, visual).master_points.used, 5);

    // Copy the pobrs code and import it as a new tree.
    visual.write_to_clipboard(ClipboardItem::new_string(String::new()));
    click(visual, "atlas-copy-code");
    let code = clipboard_text(visual).unwrap_or_default();
    new_poe2_tree(&app, visual);
    let imported = controller.update(visual, |controller, cx| controller.import_code(&code, cx));
    assert!(imported.is_ok(), "{imported:?}");
    settle(visual);
    assert_eq!(keystones(&app, visual), picked);
}

#[gpui::test]
fn poe1_sidebar_has_no_tabs(cx: &mut TestAppContext) {
    let Some((shell, _)) = open_new_tree("atlas_masters_poe1", cx) else {
        return;
    };
    assert!(shell.cx.debug_bounds("atlas-sidebar").is_some());
    assert!(shell.cx.debug_bounds("atlas-tab-masters").is_none());
    assert!(shell.cx.debug_bounds("atlas-masters").is_none());
}
