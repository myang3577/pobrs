//! GPUI tests for `BuildSetSelector`, `SetManagerModal`, `ItemSetManagerModal`,
//! `TreeSpecManagerModal`, `ImportTreeDialog`, `ExportTreeDialog`, and Tree tab `Ctrl+M`.

use gpui::{AppContext, Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};
use pob_build::{SetKind, TreeSpecRow};
use pob_desktop::dialogs::sets::tree_specs::format_spec_row;
use pob_desktop::dialogs::sets::{ItemSetManagerModal, SetManagerModal, TreeSpecManagerModal};
use pob_desktop::widgets::sets::BuildSetSelector;
use pob_desktop::{DesktopApp, SessionController, TabId};

use super::{open_shell, write_both_games};
use crate::support::app::new_fixture;

fn skill_set_titles(
    session: &Entity<SessionController>,
    visual: &VisualTestContext,
) -> Vec<String> {
    session.read_with(visual, |s, _| {
        s.build().map_or_else(Vec::new, |b| {
            b.sets
                .skill_sets
                .iter()
                .map(|set| set.title.clone())
                .collect()
        })
    })
}

#[test]
fn formats_tree_spec_manager_rows_with_and_without_older_version() {
    let older = TreeSpecRow {
        id: 1,
        title: "Mapping".to_owned(),
        class_name: "Marauder".to_owned(),
        ascendancy_name: Some("Juggernaut".to_owned()),
        points_used: 98,
        version: "3.28".to_owned(),
        version_is_latest: false,
    };
    let latest = TreeSpecRow {
        id: 2,
        title: "Leveling".to_owned(),
        class_name: "Marauder".to_owned(),
        ascendancy_name: None,
        points_used: 12,
        version: "3.30".to_owned(),
        version_is_latest: true,
    };
    assert_eq!(
        format_spec_row(&older),
        "[3.28] Mapping (Juggernaut, 98 points)"
    );
    assert_eq!(format_spec_row(&latest), "Leveling (Marauder, 12 points)");
}

#[gpui::test]
fn set_selector_disables_single_set_and_manages_skill_set_lifecycle(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("sets_skill_lifecycle") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_app, session, visual) = open_shell(&fixture, data_dir, cx);

    let session_ref = session.clone();
    let selector = visual.update(|_, cx| cx.new(|cx| BuildSetSelector::skill_set(session_ref, cx)));
    visual.run_until_parked();

    selector.update(visual, BuildSetSelector::open_manager);
    assert!(selector.read_with(visual, |s, _| s.is_manager_open()));
    selector.update(visual, BuildSetSelector::close_manager);

    let session_ref = session.clone();
    let modal = visual
        .update(|_, cx| cx.new(|cx| SetManagerModal::new(session_ref, SetKind::SkillSet, cx)));
    visual.run_until_parked();

    modal.update_in(visual, |m, window, cx| {
        m.open_new(window, cx);
        assert_eq!(m.prompt_name(cx).as_deref(), Some("New Skill Set"));
        m.set_prompt_name("Bossing", cx);
        m.submit_prompt(window, cx);
    });
    visual.run_until_parked();
    assert_eq!(
        skill_set_titles(&session, visual),
        vec!["Default", "Bossing"]
    );

    let second_id = session.read_with(visual, |s, _| {
        s.build()?.sets.skill_sets.get(1).map(|set| set.id)
    });
    assert!(second_id.is_some(), "the second skill set exists");
    let Some(second_id) = second_id else {
        return;
    };
    modal.update_in(visual, |m, window, cx| {
        m.select(Some(second_id), cx);
        m.open_copy(window, cx);
        assert_eq!(m.prompt_name(cx).as_deref(), Some("Bossing"));
        m.set_prompt_name("Clear", cx);
        m.submit_prompt(window, cx);
    });
    visual.run_until_parked();

    let third_id = session.read_with(visual, |s, _| {
        s.build()?.sets.skill_sets.get(2).map(|set| set.id)
    });
    assert!(third_id.is_some(), "the third skill set exists");
    let Some(third_id) = third_id else {
        return;
    };
    modal.update_in(visual, |m, window, cx| {
        m.select(Some(third_id), cx);
        m.open_rename(window, cx);
        m.set_prompt_name("Mapping", cx);
        m.submit_prompt(window, cx);
    });
    visual.run_until_parked();
    assert_eq!(
        skill_set_titles(&session, visual),
        vec!["Default", "Bossing", "Mapping"]
    );

    // Reorder Mapping onto Bossing (pos 3 -> pos 2), then delete and undo.
    modal.update(visual, |m, cx| m.move_row(third_id, Some(second_id), cx));
    visual.run_until_parked();
    assert_eq!(
        skill_set_titles(&session, visual),
        vec!["Default", "Mapping", "Bossing"]
    );

    modal.update_in(visual, |m, window, cx| {
        m.select(Some(third_id), cx);
        m.open_delete(cx);
        assert!(m.has_prompt());
        m.submit_prompt(window, cx);
    });
    visual.run_until_parked();
    assert_eq!(skill_set_titles(&session, visual).len(), 2);

    session.update(visual, SessionController::undo);
    visual.run_until_parked();
    assert_eq!(skill_set_titles(&session, visual).len(), 3);
}

#[gpui::test]
fn item_set_manager_shares_and_restores_sets_across_panes(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("sets_shared_items") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_app, session, visual) = open_shell(&fixture, data_dir, cx);

    let session_ref = session.clone();
    let modal = visual.update(|_, cx| cx.new(|cx| ItemSetManagerModal::new(session_ref, cx)));
    visual.run_until_parked();
    assert_eq!(
        modal.read_with(visual, |m, _| m.shared_sets().map(<[_]>::len)),
        Some(0)
    );

    let build_set_id = session.read_with(visual, |s, _| {
        s.build()?.sets.item_sets.first().map(|set| set.id)
    });
    assert!(build_set_id.is_some(), "the build has an gear set");
    let Some(build_set_id) = build_set_id else {
        return;
    };
    modal.update(visual, |m, cx| m.share_from_build(build_set_id, 1, cx));
    visual.run_until_parked();
    assert_eq!(
        modal.read_with(visual, |m, _| m.shared_sets().map(<[_]>::len)),
        Some(1)
    );

    let shared_id = modal.read_with(visual, |m, _| {
        m.shared_sets()
            .and_then(|list| list.first())
            .map(|set| set.id)
    });
    assert!(shared_id.is_some(), "the shared gear set exists");
    let Some(shared_id) = shared_id else {
        return;
    };
    modal.update(visual, |m, cx| m.add_to_build(shared_id, 2, cx));
    visual.run_until_parked();
    assert_eq!(
        session.read_with(visual, |s, _| s.build().map(|b| b.sets.item_sets.len())),
        Some(2)
    );

    modal.update(visual, |m, cx| {
        m.select_shared(Some(shared_id), cx);
        m.open_shared_delete(cx);
    });
    assert!(modal.read_with(visual, |m, _| m.has_prompt()));
    modal.update_in(visual, |m, window, cx| {
        m.submit_shared_prompt(window, cx);
    });
    visual.run_until_parked();
    assert_eq!(
        modal.read_with(visual, |m, _| m.shared_sets().map(<[_]>::len)),
        Some(0)
    );
}

#[gpui::test]
fn tree_spec_manager_handles_ctrl_m_copy_export_and_import_url(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("sets_tree_specs") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);

    let tree = app.read_with(visual, |a, _| a.tree_tab().clone());
    assert!(!tree.read_with(visual, |t, _| t.is_spec_manager_open()));
    tree.update(visual, pob_desktop::tabs::tree::TreeTab::open_spec_manager);
    visual.run_until_parked();
    assert!(tree.read_with(visual, |t, _| t.is_spec_manager_open()));
    assert!(tree.read_with(visual, |t, _| t.has_open_modal()));

    let session_ref = session.clone();
    let modal =
        visual.update(|_, cx| cx.new(|cx| TreeSpecManagerModal::new(session_ref, true, cx)));
    visual.run_until_parked();
    assert_eq!(modal.read_with(visual, |m, _| m.spec_rows().len()), 1);

    modal.update_in(visual, |m, window, cx| {
        m.select(Some(1), cx);
        m.open_copy(window, cx);
        m.set_prompt_name("Leveling 2", cx);
        m.submit_prompt(window, cx);
    });
    visual.run_until_parked();
    assert_eq!(
        session.read_with(visual, |s, _| {
            let b = s.build()?;
            Some((b.sets.tree_specs.len(), b.sets.active_spec))
        }),
        Some((2, 1))
    );
    assert_eq!(modal.read_with(visual, |m, _| m.selected_id()), Some(2));

    modal.update_in(visual, TreeSpecManagerModal::open_export_url);
    visual.run_until_parked();
    let export_dialog = modal.read_with(visual, |m, _| m.export_dialog());
    assert!(export_dialog.is_some(), "the export dialog opens");
    let Some(export_dialog) = export_dialog else {
        return;
    };
    let exported_url = export_dialog.read_with(visual, |d, _| d.url().to_owned());
    assert_ne!(exported_url, "");
    export_dialog.update(visual, |d, cx| d.copy_url(cx));
    assert_eq!(
        visual.read_from_clipboard().and_then(|item| item.text()),
        Some(exported_url.clone())
    );

    modal.update_in(visual, TreeSpecManagerModal::open_import_url);
    visual.run_until_parked();
    let import_dialog = modal.read_with(visual, |m, _| m.import_dialog());
    assert!(import_dialog.is_some(), "the import dialog opens");
    let Some(import_dialog) = import_dialog else {
        return;
    };
    import_dialog.update(visual, |d, cx| {
        d.set_title("Bad Tree", cx);
        d.set_url("not-a-valid-url", cx);
        d.submit(cx);
    });
    visual.run_until_parked();
    assert!(import_dialog.read_with(visual, |d, _| d.error().is_some()));

    import_dialog.update(visual, |d, cx| {
        d.set_title("  Imported Spec  ", cx);
        d.set_url(format!("  {exported_url}  "), cx);
        d.submit(cx);
    });
    visual.run_until_parked();
    assert!(modal.read_with(visual, |m, _| m.import_dialog().is_none()));
    assert_eq!(
        session.read_with(visual, |s, _| s.build().map(|b| b.sets.tree_specs.len())),
        Some(3)
    );
}

#[gpui::test]
fn a_queued_set_edit_makes_new_build_ask_to_save(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("sets_queued_edit_guard") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    assert!(!session.read_with(visual, |s, _| s.is_dirty()));

    // The guard must see the set edit while it still waits in the queue.
    session.update(visual, |s, cx| {
        s.create_set(
            SetKind::SkillSet,
            "Bossing".to_owned(),
            false,
            |_, _| {},
            cx,
        );
    });
    app.update(visual, DesktopApp::request_new_build);
    assert!(app.read_with(visual, |a, _| a.is_unsaved_prompt_open()));

    app.update(visual, DesktopApp::cancel_pending_guard);
    visual.run_until_parked();
    assert_eq!(
        skill_set_titles(&session, visual),
        vec!["Default", "Bossing"]
    );
}

/// Opens the Skill Set manager with two sets ("Default" and active "Bossing") and returns the IDs
/// of both sets.
fn open_two_skill_sets(
    app: &Entity<DesktopApp>,
    session: &Entity<SessionController>,
    visual: &mut VisualTestContext,
) -> Option<(u32, u32)> {
    let session_ref = session.clone();
    let modal = visual
        .update(|_, cx| cx.new(|cx| SetManagerModal::new(session_ref, SetKind::SkillSet, cx)));
    modal.update_in(visual, |m, window, cx| {
        m.open_new(window, cx);
        m.set_prompt_name("Bossing", cx);
        m.submit_prompt(window, cx);
    });
    visual.run_until_parked();
    let ids = session.read_with(visual, |s, _| {
        let sets = &s.build()?.sets.skill_sets;
        Some((sets.first()?.id, sets.get(1)?.id))
    })?;
    app.update(visual, |app, cx| app.select_tab(TabId::Skills, cx));
    let selector = app.read_with(visual, |app, cx| {
        app.skills_tab().read(cx).skill_set_selector().clone()
    });
    selector.update(visual, BuildSetSelector::open_manager);
    visual.run_until_parked();
    let _ = visual.refresh();
    Some(ids)
}

#[gpui::test]
fn the_menu_of_a_set_row_sets_it_active_duplicates_and_deletes_it(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("sets_row_menu") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    let Some((first_id, _)) = open_two_skill_sets(&app, &session, visual) else {
        return;
    };
    let active = session.read_with(visual, |s, _| s.build().map(|b| b.sets.active_skill_set));
    assert_ne!(active, Some(first_id));

    let row: &'static str = format!("build-set-row-{first_id}").leak();
    let center = visual.debug_bounds(row).map(|bounds| bounds.center());
    assert!(center.is_some(), "the manager shows {row}");
    let Some(center) = center else {
        return;
    };

    // Set active | Rename · Duplicate | Delete
    visual.simulate_mouse_down(center, MouseButton::Right, Modifiers::none());
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    let active = session.read_with(visual, |s, _| s.build().map(|b| b.sets.active_skill_set));
    assert_eq!(active, Some(first_id));

    visual.simulate_mouse_down(center, MouseButton::Right, Modifiers::none());
    visual.simulate_keystrokes("down down down enter");
    visual.run_until_parked();
    let _ = visual.refresh();
    let save = visual
        .debug_bounds("set-prompt-save")
        .map(|bounds| bounds.center());
    assert!(save.is_some(), "Duplicate asks for the name of the copy");
    if let Some(save) = save {
        visual.simulate_click(save, Modifiers::none());
    }
    visual.run_until_parked();
    assert_eq!(
        skill_set_titles(&session, visual),
        vec!["Default", "Bossing", "Default"]
    );

    // Delete is the last entry.
    visual.simulate_mouse_down(center, MouseButton::Right, Modifiers::none());
    visual.simulate_keystrokes("up enter");
    visual.run_until_parked();
    let _ = visual.refresh();
    let delete = visual
        .debug_bounds("set-prompt-delete")
        .map(|bounds| bounds.center());
    assert!(delete.is_some(), "Delete asks first");
    if let Some(delete) = delete {
        visual.simulate_click(delete, Modifiers::none());
    }
    visual.run_until_parked();
    assert_eq!(
        skill_set_titles(&session, visual),
        vec!["Bossing", "Default"]
    );
}

#[gpui::test]
fn shift_f10_and_menu_key_open_the_selected_set_row_menu_at_its_bounds(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("sets_row_key_menu") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    let Some((first_id, second_id)) = open_two_skill_sets(&app, &session, visual) else {
        return;
    };
    let first_sel: &'static str = format!("build-set-row-{first_id}").leak();
    let second_sel: &'static str = format!("build-set-row-{second_id}").leak();
    let (first, second) = (
        visual.debug_bounds(first_sel),
        visual.debug_bounds(second_sel),
    );
    assert!(first.is_some() && second.is_some(), "both set rows paint");
    let (Some(first), Some(second)) = (first, second) else {
        return;
    };

    let open_and_activate = |key: &str, visual: &mut VisualTestContext| {
        visual.simulate_keystrokes(key);
        visual.run_until_parked();
        let _ = visual.refresh();
        let popup = visual.debug_bounds("menu-popup");
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        popup
    };

    // Click row 1 ("Default") to focus the list and select it; Shift+F10 opens its menu.
    visual.simulate_click(first.center(), Modifiers::none());
    visual.run_until_parked();
    let _ = visual.refresh();
    let first_popup = open_and_activate("shift-f10", visual);
    assert!(first_popup.is_some(), "Shift+F10 opens the set row menu");
    let active = session.read_with(visual, |s, _| s.build().map(|b| b.sets.active_skill_set));
    assert_eq!(
        active,
        Some(first_id),
        "Shift+F10 Enter sets Default active"
    );

    // Move to "Bossing" with Down, open its menu with the Menu key, and check its bounds.
    visual.simulate_keystrokes("down");
    visual.run_until_parked();
    let _ = visual.refresh();
    let second_popup = open_and_activate("menu", visual);
    assert!(second_popup.is_some(), "Menu key opens the second row menu");
    if let (Some(first_popup), Some(second_popup)) = (first_popup, second_popup) {
        assert!(
            second_popup.origin.y >= second.top() && second_popup.origin.y > first_popup.origin.y,
            "second row menu opens at the second row's bounds (first={:?}, second={:?}, row2={:?})",
            first_popup.origin,
            second_popup.origin,
            second,
        );
    }
    let active = session.read_with(visual, |s, _| s.build().map(|b| b.sets.active_skill_set));
    assert_eq!(
        active,
        Some(second_id),
        "Menu key Enter sets Bossing active"
    );
}
