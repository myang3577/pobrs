//! GPUI interaction tests for the Loadouts header dropdown, `Manage Loadouts`,
//! `Create Custom Loadout`, and `Loadouts` help modal.

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_desktop::{DesktopApp, WorkbenchStore};
use pob_fixtures::DesktopFixture;

use crate::{open_shell, write_both_games};

fn loadout_names(store: &Entity<WorkbenchStore>, visual: &VisualTestContext) -> Vec<String> {
    store.read_with(visual, |s, _| {
        s.build().map_or_else(Vec::new, |b| {
            b.sets.loadouts.iter().map(|l| l.name.clone()).collect()
        })
    })
}

#[gpui::test]
fn loadouts_dropdown_new_copy_rename_and_reorder_work(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("loadouts_crud") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, store, visual) = open_shell(&fixture, data_dir, cx);

    let header = app.read_with(visual, |a, _| a.header().clone());
    let selected_label = header.read_with(visual, |h, cx| {
        h.loadouts()
            .select()
            .read(cx)
            .selected_label()
            .map(str::to_owned)
    });
    assert_eq!(selected_label.as_deref(), Some("Default"));

    // Help modal opens and closes cleanly.
    app.update(visual, DesktopApp::open_loadouts_help);
    visual.run_until_parked();
    assert!(app.read_with(visual, |a, _| a.is_loadouts_help_open()));
    app.update(visual, DesktopApp::close_shell_dialog);
    visual.run_until_parked();
    assert!(!app.read_with(visual, |a, _| a.is_loadouts_help_open()));

    // Open Manage Loadouts and verify duplicate validation + New / Copy / Rename / Reorder.
    app.update(visual, DesktopApp::open_manage_loadouts);
    visual.run_until_parked();
    let Some(modal) = app.read_with(visual, |a, _| a.manage_loadouts_modal()) else {
        return;
    };

    let initial_rows = modal.read_with(
        visual,
        pob_desktop::dialogs::loadouts::ManageLoadoutsModal::formatted_rows,
    );
    assert_eq!(initial_rows.len(), 1);
    assert!(initial_rows[0].starts_with("Default ("));
    assert!(initial_rows[0].ends_with("  (Current)"));

    modal.update_in(visual, |m, window, cx| {
        m.open_new(window, cx);
        m.set_sub_dialog_name("Default", cx);
    });
    assert!(!modal.read_with(
        visual,
        pob_desktop::dialogs::loadouts::ManageLoadoutsModal::is_sub_dialog_valid
    ));
    modal.update(visual, |m, cx| {
        m.set_sub_dialog_name("Bossing", cx);
        m.submit_sub_dialog(cx);
    });
    visual.run_until_parked();

    modal.update_in(visual, |m, window, cx| {
        m.select(Some("Default".to_owned()), cx);
        m.open_copy(window, cx);
        m.set_sub_dialog_name("Mapping", cx);
        m.submit_sub_dialog(cx);
    });
    visual.run_until_parked();

    modal.update_in(visual, |m, window, cx| {
        m.select(Some("Mapping".to_owned()), cx);
        m.open_rename(window, cx);
        m.set_sub_dialog_name("Clear", cx);
        m.submit_sub_dialog(cx);
    });
    visual.run_until_parked();
    assert_eq!(
        loadout_names(&store, visual),
        vec!["Default", "Bossing", "Clear"]
    );

    modal.update(visual, |m, cx| m.reorder(2, 0, cx));
    visual.run_until_parked();
    assert_eq!(
        loadout_names(&store, visual),
        vec!["Clear", "Default", "Bossing"]
    );
}

#[gpui::test]
fn loadouts_activate_delete_and_custom_creation_work(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("loadouts_custom") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, store, visual) = open_shell(&fixture, data_dir, cx);

    app.update(visual, DesktopApp::open_manage_loadouts);
    visual.run_until_parked();
    let Some(modal) = app.read_with(visual, |a, _| a.manage_loadouts_modal()) else {
        return;
    };

    modal.update_in(visual, |m, window, cx| {
        m.open_new(window, cx);
        m.set_sub_dialog_name("Bossing", cx);
        m.submit_sub_dialog(cx);
    });
    visual.run_until_parked();

    let Some(bossing) = store.read_with(visual, |s, _| {
        s.build()?
            .sets
            .loadouts
            .iter()
            .find(|l| l.name == "Bossing")
            .cloned()
    }) else {
        return;
    };
    modal.update(visual, |m, cx| m.activate(&bossing, cx));
    visual.run_until_parked();
    assert_eq!(
        store.read_with(visual, |s, _| s.build().map(|b| b.sets.active_spec)),
        Some(bossing.tree_spec)
    );

    // Create Custom Loadout "Hybrid" from Tree 1 and Item Set 1.
    modal.update_in(visual, |m, window, cx| {
        m.select(None, cx);
        m.open_custom(window, cx);
        m.set_sub_dialog_name("Hybrid", cx);
        m.set_custom_sources(Some(1), None, Some(1), None, cx);
        m.submit_sub_dialog(cx);
    });
    visual.run_until_parked();
    assert_eq!(
        loadout_names(&store, visual),
        vec!["Default", "Bossing", "Hybrid"]
    );

    // Delete "Hybrid".
    modal.update(visual, |m, cx| {
        m.select(Some("Hybrid".to_owned()), cx);
        m.open_delete(cx);
        m.submit_sub_dialog(cx);
    });
    visual.run_until_parked();
    assert_eq!(loadout_names(&store, visual), vec!["Default", "Bossing"]);
}
