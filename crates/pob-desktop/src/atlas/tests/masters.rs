//! GPUI tests for the `Masters` tab of the `PoE` 2 sidebar: the tabs, the Master radio, keystone
//! picks up to the Master points, undo and redo, Totals, and the round trips through a save and a
//! `pobrs-atlas:` code.

use gpui::{ClipboardItem, Entity, TestAppContext, VisualTestContext};
use pob_build::atlas::{AtlasMasterPicks, AtlasVariant};
use pob_core::Game;

use super::{
    atlas_parts, click, clipboard_text, open_game_window, open_new_tree, save_atlas_as, settle,
    show_atlas_tree, snapshot,
};
use crate::DesktopApp;
use crate::atlas::controller::AtlasController;
use crate::atlas::masters::points_used_message;

/// The Master picks of the active loadout.
fn picks(app: &Entity<DesktopApp>, visual: &VisualTestContext) -> Option<AtlasMasterPicks> {
    snapshot(app, visual).tree.active()?.master.clone()
}

/// The picked keystones of the active loadout, in their saved order.
fn keystones(app: &Entity<DesktopApp>, visual: &VisualTestContext) -> Vec<String> {
    picks(app, visual).map_or_default(|picks| picks.keystones.into_iter().collect())
}

fn error(app: &Entity<DesktopApp>, visual: &VisualTestContext) -> Option<String> {
    let (controller, _) = atlas_parts(app, visual);
    controller.read_with(visual, |controller, _| {
        controller.error().map(str::to_owned)
    })
}

/// Starts a new `PoE` 2 atlas tree, which has no Master.
fn new_poe2_tree(app: &Entity<DesktopApp>, visual: &mut VisualTestContext) {
    let (controller, _) = atlas_parts(app, visual);
    controller.update(visual, |controller, cx| {
        controller.new_tree(Game::Poe2, AtlasVariant::Standard, cx);
    });
    settle(visual);
    assert_eq!(picks(app, visual), None);
}

/// Opens the `Masters` tab, picks Doryani, and picks four of his keystones across the rows.
fn pick_four_doryani_keystones(app: &Entity<DesktopApp>, visual: &mut VisualTestContext) {
    click(visual, "atlas-tab-masters");
    click(visual, "atlas-master-Doryani");
    for selector in [
        "atlas-master-pick-DoryaniKeystone1",
        "atlas-master-pick-DoryaniKeystone6",
        "atlas-master-pick-DoryaniKeystone9",
        "atlas-master-pick-DoryaniKeystone12",
    ] {
        click(visual, selector);
    }
    assert_eq!(snapshot(app, visual).master_points.used, 4);
}

#[gpui::test]
fn masters_tab_picks_master_and_keystones_up_to_its_points_with_undo(cx: &mut TestAppContext) {
    let Some((_fixture, (app, _, mut visual))) =
        open_game_window("atlas_masters_picks", Game::Poe2, cx)
    else {
        return;
    };
    let visual = &mut visual;
    show_atlas_tree(&app, visual);
    assert!(visual.debug_bounds("atlas-tab-totals").is_some());

    // Without a Master the tab shows the radio and no keystones.
    click(visual, "atlas-tab-masters");
    assert!(visual.debug_bounds("atlas-masters").is_some());
    assert!(visual.debug_bounds("atlas-master-description").is_none());
    assert!(
        visual
            .debug_bounds("atlas-master-pick-DoryaniKeystone1")
            .is_none()
    );

    pick_four_doryani_keystones(&app, visual);
    assert_eq!(
        picks(&app, visual).map(|picks| picks.master),
        Some("Doryani".to_owned())
    );
    assert!(visual.debug_bounds("atlas-master-description").is_some());

    // A fifth pick is refused with a message; removing a pick clears it.
    click(visual, "atlas-master-pick-DoryaniKeystone2");
    assert_eq!(snapshot(&app, visual).master_points.used, 4);
    assert_eq!(error(&app, visual), Some(points_used_message(4)));
    assert!(visual.debug_bounds("atlas-error").is_some());
    click(visual, "atlas-master-pick-DoryaniKeystone12");
    assert_eq!(
        keystones(&app, visual),
        ["DoryaniKeystone1", "DoryaniKeystone6", "DoryaniKeystone9"]
    );
    assert_eq!(error(&app, visual), None);

    // Each pick is an undoable edit.
    let (controller, _) = atlas_parts(&app, visual);
    controller.update(visual, AtlasController::undo);
    settle(visual);
    assert_eq!(snapshot(&app, visual).master_points.used, 4);
    controller.update(visual, AtlasController::redo);
    settle(visual);
    assert_eq!(snapshot(&app, visual).master_points.used, 3);

    // The picked keystones join the Totals.
    click(visual, "atlas-tab-totals");
    assert!(
        visual
            .debug_bounds("atlas-master-keystone-DoryaniKeystone6")
            .is_some()
    );
    assert!(visual.debug_bounds("atlas-total-group-master").is_some());

    // Another Master clears the picks, and None clears the Master; undo restores both.
    click(visual, "atlas-tab-masters");
    click(visual, "atlas-master-Hilda");
    assert_eq!(
        picks(&app, visual).map(|picks| (picks.master, picks.keystones.len())),
        Some(("Hilda".to_owned(), 0))
    );
    click(visual, "atlas-master-none");
    assert_eq!(picks(&app, visual), None);
    assert_eq!(snapshot(&app, visual).master_points.used, 0);
    controller.update(visual, AtlasController::undo);
    controller.update(visual, AtlasController::undo);
    settle(visual);
    assert_eq!(keystones(&app, visual).len(), 3);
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
    pick_four_doryani_keystones(&app, visual);
    let picked = picks(&app, visual);
    assert!(picked.is_some());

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
    assert_eq!(picks(&app, visual), picked);
    assert_eq!(snapshot(&app, visual).master_points.used, 4);

    // Copy the pobrs code and import it as a new tree.
    visual.write_to_clipboard(ClipboardItem::new_string(String::new()));
    click(visual, "atlas-copy-code");
    let code = clipboard_text(visual).unwrap_or_default();
    new_poe2_tree(&app, visual);
    let imported = controller.update(visual, |controller, cx| controller.import_code(&code, cx));
    assert!(imported.is_ok(), "{imported:?}");
    settle(visual);
    assert_eq!(picks(&app, visual), picked);
    click(visual, "atlas-tab-masters");
    assert!(visual.debug_bounds("atlas-master-description").is_some());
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
