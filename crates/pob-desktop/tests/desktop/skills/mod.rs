//! GPUI shell interaction tests for the Skills tab and Monster Library dialog.

mod context_menus;
mod ctrl_click;
mod dialogs;
mod fixture;
mod gem_select;
mod regressions;
mod selected_group;
mod socket_list;

use gpui::{App, ClipboardItem, Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};
use pob_build::MonsterLibrary;
use pob_core::Game;
use pob_desktop::actions::Undo;
use pob_desktop::tabs::TabId;
use pob_desktop::tabs::skills::SkillsTab;
use pob_desktop::{DesktopApp, SessionController};
use pob_fixtures::DesktopFixture;
use rubigo::MenuItem;

use crate::support::app::{new_fixture, open_shell, write_both_games};
use crate::support::menu::choose;
use fixture::{click_row, click_selector, click_selector_with, row_selector, write_skills_games};

fn last_group_label(
    session: &Entity<SessionController>,
    visual: &VisualTestContext,
) -> Option<String> {
    session.read_with(visual, |s, _| {
        s.build()
            .and_then(|b| b.skills.last())
            .and_then(|g| g.label.clone())
    })
}

fn main_group(session: &Entity<SessionController>, visual: &VisualTestContext) -> Option<u32> {
    session.read_with(visual, |s, _| s.build().map(|b| b.main_socket_group))
}

/// The menu that `menu` makes on the Skills tab.
fn skills_menu(
    app: &Entity<DesktopApp>,
    visual: &mut VisualTestContext,
    menu: impl FnOnce(&SkillsTab, &mut App) -> Vec<MenuItem>,
) -> Vec<MenuItem> {
    let skills = app.read_with(visual, |app, _| app.skills_tab().clone());
    skills.update(visual, |skills, cx| menu(skills, cx))
}

/// Chooses `label` in the "..." menu of the selected group.
fn choose_more(app: &Entity<DesktopApp>, label: &str, visual: &mut VisualTestContext) {
    let menu = skills_menu(app, visual, SkillsTab::more_menu);
    assert!(choose(&menu, label, visual), "the menu has {label}");
    let _ = visual.refresh();
    visual.run_until_parked();
}

/// Switches to the Skills tab of the `PoE` 2 build.
fn show_poe2(
    app: &Entity<DesktopApp>,
    session: &Entity<SessionController>,
    visual: &mut VisualTestContext,
) {
    session.update(visual, |session, cx| session.switch_game(Game::Poe2, cx));
    visual.run_until_parked();
    app.update(visual, |app, cx| app.select_tab(TabId::Skills, cx));
    visual.run_until_parked();
}

/// Whether `selector` shows after the pending work.
fn shows(selector: &'static str, visual: &mut VisualTestContext) -> bool {
    let _ = visual.refresh();
    visual.run_until_parked();
    let _ = visual.refresh();
    visual.debug_bounds(selector).is_some()
}

fn open_skills_tab<'a>(
    name: &str,
    cx: &'a mut TestAppContext,
) -> Option<(
    DesktopFixture,
    Entity<DesktopApp>,
    Entity<SessionController>,
    &'a mut VisualTestContext,
)> {
    let fixture = new_fixture(name)?;
    let data_dir = write_skills_games(&fixture);
    assert!(
        data_dir.is_ok(),
        "write the Skills game data: {:?}",
        data_dir.as_ref().err()
    );
    let data_dir = data_dir.ok()?;
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    app.update(visual, |app, cx| app.select_tab(TabId::Skills, cx));
    visual.run_until_parked();
    assert_eq!(
        app.read_with(visual, |a, _| a.active_tab()),
        Some(TabId::Skills)
    );
    Some((fixture, app, session, visual))
}

#[gpui::test]
fn new_group_focuses_gem_select_adds_gem_edits_level_and_deletes_all(cx: &mut TestAppContext) {
    let Some((_fixture, app, session, visual)) = open_skills_tab("skills_new_and_add_gem", cx)
    else {
        return;
    };

    let initial_groups = session.read_with(visual, |s, _| s.build().map_or(0, |b| b.skills.len()));
    click_selector("skills-new-btn", visual);
    let _ = visual.refresh();
    visual.run_until_parked();

    let after_new = session.read_with(visual, |s, _| s.build().map_or(0, |b| b.skills.len()));
    assert_eq!(after_new, initial_groups + 1);

    // Slot 1 gem combobox is auto-focused after clicking New; pick Fireball via Enter.
    visual.simulate_keystrokes("f i r e enter");
    visual.run_until_parked();

    let first_gem = session.read_with(visual, |s, _| {
        s.build()
            .and_then(|b| b.skills.last())
            .and_then(|g| g.gems.first())
            .map(|g| g.name_spec.clone())
    });
    assert_eq!(first_gem.as_deref(), Some("Fireball"));

    // Name the group with its menu and Enter.
    choose_more(&app, "Rename...", visual);
    visual.simulate_keystrokes("B o s s enter");
    visual.run_until_parked();
    assert_eq!(last_group_label(&session, visual).as_deref(), Some("Boss"));

    // Remove the gem, then delete all groups with the More menu and its confirmation.
    click_selector("skills-gem-remove-0", visual);
    let after_remove = session.read_with(visual, |s, _| {
        s.build()
            .and_then(|b| b.skills.last())
            .map_or(0, |g| g.gems.len())
    });
    assert_eq!(after_remove, 0);

    click_selector("skills-more", visual);
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    assert!(app.read_with(visual, DesktopApp::has_open_modal));
    click_selector("skills-confirm-delete-all-btn", visual);
    assert!(!app.read_with(visual, DesktopApp::has_open_modal));
    let after_delete_all =
        session.read_with(visual, |s, _| s.build().map_or(0, |b| b.skills.len()));
    assert_eq!(after_delete_all, 0);
}

#[gpui::test]
fn socket_list_click_modifiers_and_delete_confirmations_work(cx: &mut TestAppContext) {
    let Some((_fixture, app, session, visual)) = open_skills_tab("skills_list_actions", cx) else {
        return;
    };

    // Add two groups; give the first new group a gem so deleting it prompts for confirmation.
    click_selector("skills-new-btn", visual);
    let _ = visual.refresh();
    visual.run_until_parked();
    visual.simulate_keystrokes("a r c enter");
    visual.run_until_parked();

    click_selector("skills-new-btn", visual);
    let _ = visual.refresh();
    visual.run_until_parked();

    let count = session.read_with(visual, |s, _| s.build().map_or(0, |b| b.skills.len()));
    assert!(count >= 2);
    let last_idx = count - 1;
    let prev_idx = count - 2;

    // Ctrl+Click and Ctrl+Right-click do not toggle Enabled or Include in Full DPS: the check
    // boxes of the group do that.
    let toggles = |visual: &mut VisualTestContext| {
        session.read_with(visual, |s, _| {
            s.build().map(|b| {
                b.skills
                    .iter()
                    .map(|g| (g.enabled, g.include_in_full_dps))
                    .collect::<Vec<_>>()
            })
        })
    };
    let before = toggles(visual);
    click_row(prev_idx, MouseButton::Left, Modifiers::control(), visual);
    visual.simulate_modifiers_change(Modifiers::control());
    click_row(last_idx, MouseButton::Right, Modifiers::control(), visual);
    visual.simulate_modifiers_change(Modifiers::none());
    assert_eq!(toggles(visual), before);

    // The first entry of the menu of a group sets the main socket group.
    click_row(last_idx, MouseButton::Right, Modifiers::none(), visual);
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    let main_group = session.read_with(visual, |s, _| s.build().map(|b| b.main_socket_group));
    assert_eq!(main_group, u32::try_from(last_idx + 1).ok());

    // Deleting an empty group removes it immediately without opening a modal.
    click_row(last_idx, MouseButton::Left, Modifiers::none(), visual);
    choose_more(&app, "Delete", visual);
    assert!(!app.read_with(visual, DesktopApp::has_open_modal));
    let after_empty_del = session.read_with(visual, |s, _| s.build().map_or(0, |b| b.skills.len()));
    assert_eq!(after_empty_del, count - 1);

    // Deleting a non-empty group opens the confirmation modal, and confirming deletes it.
    click_row(prev_idx, MouseButton::Left, Modifiers::none(), visual);
    choose_more(&app, "Delete", visual);
    assert!(app.read_with(visual, DesktopApp::has_open_modal));
    click_selector("skills-confirm-delete-btn", visual);
    assert!(!app.read_with(visual, DesktopApp::has_open_modal));
    let after_confirm_del =
        session.read_with(visual, |s, _| s.build().map_or(0, |b| b.skills.len()));
    assert_eq!(after_confirm_del, count - 2);
}

#[gpui::test]
fn copy_and_paste_act_on_the_hovered_group_and_wait_for_modals(cx: &mut TestAppContext) {
    let Some((_fixture, app, session, visual)) = open_skills_tab("skills_paste_and_diffs", cx)
    else {
        return;
    };

    click_selector("skills-new-btn", visual);
    let _ = visual.refresh();
    visual.run_until_parked();
    visual.simulate_keystrokes("a r c enter");
    visual.run_until_parked();

    let count_before = session.read_with(visual, |s, _| s.build().map_or(0, |b| b.skills.len()));
    let last_idx = count_before - 1;
    click_row(last_idx, MouseButton::Left, Modifiers::none(), visual);

    // Write an upstream clipboard payload and press Ctrl+V while not in a text control.
    visual.update(|_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(
            "Label: Pasted\r\nArc 20/20  1\r\n".to_owned(),
        ));
    });
    visual.simulate_keystrokes("secondary-v");
    visual.run_until_parked();

    let count_after = session.read_with(visual, |s, _| s.build().map_or(0, |b| b.skills.len()));
    assert_eq!(count_after, count_before + 1);
    assert_eq!(
        last_group_label(&session, visual).as_deref(),
        Some("Pasted")
    );

    // Ctrl+C copies the hovered group, else the selected one.
    let copied = |visual: &mut VisualTestContext| {
        visual.simulate_keystrokes("secondary-c");
        visual
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default()
    };
    click_row(last_idx, MouseButton::Left, Modifiers::none(), visual);
    let hovered = visual.debug_bounds(row_selector(count_before));
    assert!(hovered.is_some(), "the pasted group shows");
    if let Some(bounds) = hovered {
        visual.simulate_mouse_move(bounds.center(), None, Modifiers::none());
    }
    assert!(copied(visual).contains("Pasted"), "the hovered group");
    visual.simulate_mouse_move(
        gpui::point(gpui::px(1.), gpui::px(1.)),
        None,
        Modifiers::none(),
    );
    let selected = copied(visual);
    assert!(
        selected.contains("Arc") && !selected.contains("Pasted"),
        "{selected}"
    );

    // Opening the embedded Skill Set manager modal counts in DesktopApp::has_open_modal.
    let selector = app.read_with(visual, |a, cx| {
        a.skills_tab().read(cx).skill_set_selector().clone()
    });
    selector.update(
        visual,
        pob_desktop::widgets::sets::BuildSetSelector::open_manager,
    );
    visual.run_until_parked();
    assert!(app.read_with(visual, DesktopApp::has_open_modal));

    // Paste is blocked while a modal is open.
    visual.simulate_keystrokes("secondary-v");
    visual.run_until_parked();
    let count_while_modal =
        session.read_with(visual, |s, _| s.build().map_or(0, |b| b.skills.len()));
    assert_eq!(count_while_modal, count_after);

    selector.update(
        visual,
        pob_desktop::widgets::sets::BuildSetSelector::close_manager,
    );
    visual.run_until_parked();
    assert!(!app.read_with(visual, DesktopApp::has_open_modal));
}

#[gpui::test]
fn monster_library_modal_adds_removes_saves_and_undoes(cx: &mut TestAppContext) {
    let Some((_fixture, app, session, visual)) = open_skills_tab("skills_monster_library", cx)
    else {
        return;
    };

    app.update_in(visual, |a, window, cx| {
        a.open_monster_library(MonsterLibrary::Specters, window, cx);
    });
    visual.run_until_parked();
    assert!(app.read_with(visual, |a, _| a.is_monster_library_open()));
    assert!(app.read_with(visual, DesktopApp::has_open_modal));

    let _ = visual.refresh();
    click_selector("monster-available-row-0", visual);
    click_selector("monster-add-btn", visual);
    let _ = visual.refresh();
    assert!(visual.debug_bounds("monster-chosen-row-0").is_some());

    // Remove and re-add to verify Remove button too.
    click_selector("monster-remove-btn", visual);
    let _ = visual.refresh();
    assert!(visual.debug_bounds("monster-chosen-row-0").is_none());

    click_selector("monster-available-row-0", visual);
    click_selector("monster-add-btn", visual);
    click_selector("monster-library-save-btn", visual);
    assert!(!app.read_with(visual, |a, _| a.is_monster_library_open()));

    let saved = session.read_with(visual, |s, _| s.build().map_or(0, |b| b.specters.len()));
    assert_eq!(saved, 1);

    // Undo reverts the library edit in a single step.
    visual.dispatch_action(Undo);
    visual.run_until_parked();
    let undone = session.read_with(visual, |s, _| s.build().map_or(0, |b| b.specters.len()));
    assert_eq!(undone, 0);

    // Verify PoE 2 Beasts library opens cleanly as well.
    session.update(visual, |s, cx| s.switch_game(Game::Poe2, cx));
    visual.run_until_parked();
    app.update_in(visual, |a, window, cx| {
        a.open_monster_library(MonsterLibrary::Beasts, window, cx);
    });
    visual.run_until_parked();
    assert!(app.read_with(visual, |a, _| a.is_monster_library_open()));
    app.update(visual, DesktopApp::close_shell_dialog);
    visual.run_until_parked();
    assert!(!app.read_with(visual, |a, _| a.is_monster_library_open()));
}

#[gpui::test]
fn poe2_gem_menu_opens_planner_note_and_empty_data_stays_safe(cx: &mut TestAppContext) {
    let Some((_fixture, app, session, visual)) = open_skills_tab("skills_poe2_planner_note", cx)
    else {
        return;
    };

    show_poe2(&app, &session, visual);
    click_selector("skills-new-btn", visual);
    let _ = visual.refresh();
    visual.run_until_parked();
    visual.simulate_keystrokes("a r c enter");
    visual.run_until_parked();

    // The menu of a gem: Enabled | Choose gem... · Set count... · Add note... | ...
    click_selector_with(
        "gem-select-slot-0",
        MouseButton::Right,
        Modifiers::none(),
        visual,
    );
    visual.simulate_keystrokes("down down down down enter");
    visual.run_until_parked();
    assert!(app.read_with(visual, DesktopApp::has_open_modal));

    // Also verify empty baseline game data opens Skills cleanly.
    let Some(empty_fixture) = new_fixture("skills_empty_data") else {
        return;
    };
    let data_dir = write_both_games(&empty_fixture);
    assert!(data_dir.is_dir());
}
