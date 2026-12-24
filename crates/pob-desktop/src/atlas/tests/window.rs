//! The atlas tree window: allocate and refund, choices, undo and redo, loadouts, the variant, the
//! search, and the title.

use gpui::{Focusable, TestAppContext};
use pob_build::atlas::AtlasVariant;
use pob_core::Game;
use rubigo::SelectEvent;

use super::{
    CHOICE_NODE, DELIRIUM_EFFECT, START_NEIGHBOR_A, START_NEIGHBOR_B, click, click_node,
    open_atlas_shell, open_new_tree, settle, show_atlas_tree, snapshot,
};
use crate::actions::{Redo, Undo};
use crate::atlas::loadouts::loadout_menu;
use crate::widgets::context_menu::test_support::{entry, run};

#[gpui::test]
fn a_new_tree_shows_the_window_and_clicks_allocate_and_refund(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_shell("atlas_window_allocate", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);
    show_atlas_tree(&app, visual);
    assert!(visual.debug_bounds("atlas-sidebar").is_some());
    assert_eq!(snapshot(&app, visual).points.used, 0);
    assert_eq!(snapshot(&app, visual).points.budget, 150);
    assert_eq!(
        visual.window_title().as_deref(),
        Some("Unnamed atlas tree · w1")
    );

    click_node(&app, visual, START_NEIGHBOR_A);
    let allocated = snapshot(&app, visual);
    assert_eq!(allocated.points.used, 1);
    assert!(allocated.is_dirty);
    let total = allocated.totals.stats.first().map(|line| line.text.clone());
    assert_eq!(
        total.as_deref(),
        Some("2% increased Maps found in your Maps")
    );
    assert!(visual.debug_bounds("atlas-total-0").is_some());
    assert!(visual.debug_bounds("rail-dirty-atlas").is_some());
    assert_eq!(
        visual.window_title().as_deref(),
        Some("• Unnamed atlas tree · w1")
    );

    // A click on the allocated node refunds it, which restores the clean tree.
    click_node(&app, visual, START_NEIGHBOR_A);
    let refunded = snapshot(&app, visual);
    assert_eq!(refunded.points.used, 0);
    assert_eq!(
        refunded.totals.stats,
        [] as [pob_build::atlas::planner::AtlasStatLine; 0]
    );
    assert!(!refunded.is_dirty);
}

#[gpui::test]
fn the_choice_dialog_chooses_clears_and_refunds_a_choice_node(cx: &mut TestAppContext) {
    let Some((shell, workspace)) = open_new_tree("atlas_window_choice", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);

    click_node(&app, visual, CHOICE_NODE);
    let path_points = snapshot(&app, visual).points.used;
    assert!(path_points > 1, "the path to the choice node allocates");
    assert!(workspace.read_with(visual, |w, _| w.choice_target().is_none()));

    // A click on the allocated choice node opens its options.
    click_node(&app, visual, CHOICE_NODE);
    let target = workspace.read_with(visual, |w, _| w.choice_target().cloned());
    let Some(target) = target else {
        unreachable!("the choice dialog opens");
    };
    assert_eq!(target.node_id, CHOICE_NODE);
    assert_eq!(target.chosen, None);
    assert!(app.read_with(visual, crate::app::DesktopApp::has_open_modal));
    assert!(
        target
            .options
            .iter()
            .any(|option| option.effect_id == DELIRIUM_EFFECT),
        "Delirium is an option"
    );
    assert!(visual.debug_bounds("atlas-choice-0").is_some());
    workspace.update(visual, |w, cx| w.choose(Some(DELIRIUM_EFFECT), cx));
    settle(visual);
    let chosen = snapshot(&app, visual);
    let active = chosen.tree.active().cloned().unwrap_or_default();
    assert_eq!(active.choices.get(&CHOICE_NODE), Some(&DELIRIUM_EFFECT));
    assert!(workspace.read_with(visual, |w, _| w.choice_target().is_none()));
    assert!(
        chosen
            .totals
            .stats
            .iter()
            .any(|line| line.text.contains("Delirium")),
        "the chosen effect adds its lines: {:?}",
        chosen.totals.stats
    );

    // Clear choice, then Refund.
    click_node(&app, visual, CHOICE_NODE);
    click(visual, "atlas-choice-clear");
    let cleared = snapshot(&app, visual);
    let active = cleared.tree.active().cloned().unwrap_or_default();
    assert!(active.choices.is_empty());
    click_node(&app, visual, CHOICE_NODE);
    click(visual, "atlas-choice-refund");
    assert_eq!(snapshot(&app, visual).points.used, path_points - 1);
}

#[gpui::test]
fn undo_and_redo_follow_the_keys_and_the_buttons(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_shell("atlas_window_undo", cx) else {
        return;
    };
    let (app, session, visual) = (shell.app, shell.session, shell.cx);
    show_atlas_tree(&app, visual);
    click_node(&app, visual, START_NEIGHBOR_A);
    click_node(&app, visual, START_NEIGHBOR_B);
    assert_eq!(snapshot(&app, visual).points.used, 2);

    visual.dispatch_action(Undo);
    settle(visual);
    assert_eq!(snapshot(&app, visual).points.used, 1);
    visual.dispatch_action(Redo);
    settle(visual);
    assert_eq!(snapshot(&app, visual).points.used, 2);
    click(visual, "header-undo");
    assert_eq!(snapshot(&app, visual).points.used, 1);
    click(visual, "header-redo");
    assert_eq!(snapshot(&app, visual).points.used, 2);
    // The build keeps its own history.
    assert!(!session.read_with(visual, |s, _| s.build().is_some_and(|b| b.session.can_redo)));

    // Reset refunds the loadout, and Undo brings it back.
    click(visual, "atlas-reset");
    assert_eq!(snapshot(&app, visual).points.used, 0);
    click(visual, "header-undo");
    assert_eq!(snapshot(&app, visual).points.used, 2);
}

#[gpui::test]
fn mod_z_and_mod_shift_z_still_work_after_the_undo_or_redo_button_disables(
    cx: &mut TestAppContext,
) {
    let Some(shell) = open_atlas_shell("atlas_window_undo_focus", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);
    let mod_z = if cfg!(target_os = "macos") {
        "cmd-z"
    } else {
        "ctrl-z"
    };
    let mod_shift_z = if cfg!(target_os = "macos") {
        "cmd-shift-z"
    } else {
        "ctrl-shift-z"
    };
    show_atlas_tree(&app, visual);
    click_node(&app, visual, START_NEIGHBOR_A);
    assert_eq!(snapshot(&app, visual).points.used, 1);

    // Clicking Undo disables the Undo button; Mod+Shift+Z must still route without another click.
    click(visual, "header-undo");
    assert_eq!(snapshot(&app, visual).points.used, 0);
    assert!(!snapshot(&app, visual).can_undo);

    visual.simulate_keystrokes(mod_shift_z);
    settle(visual);
    assert_eq!(
        snapshot(&app, visual).points.used,
        1,
        "Mod+Shift+Z must redo after atlas Undo disables"
    );

    // Clicking Undo then Redo disables the Redo button; Mod+Z must still route without a click.
    click(visual, "header-undo");
    click(visual, "header-redo");
    assert_eq!(snapshot(&app, visual).points.used, 1);
    assert!(!snapshot(&app, visual).can_redo);

    visual.simulate_keystrokes(mod_z);
    settle(visual);
    assert_eq!(
        snapshot(&app, visual).points.used,
        0,
        "Mod+Z must undo after atlas Redo disables"
    );
}

#[gpui::test]
fn loadouts_add_rename_switch_and_delete(cx: &mut TestAppContext) {
    let Some((shell, workspace)) = open_new_tree("atlas_window_loadouts", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);
    click_node(&app, visual, START_NEIGHBOR_A);

    click(visual, "atlas-loadout-add");
    let added = snapshot(&app, visual);
    assert_eq!(added.tree.loadouts.len(), 2);
    assert_eq!(added.tree.active_loadout, 1);
    assert_eq!(added.points.used, 0);
    assert!(visual.debug_bounds("atlas-loadout-label").is_some());

    workspace.update_in(visual, |w, window, cx| {
        w.start_rename_loadout(1, window, cx);
    });
    assert!(app.read_with(visual, crate::app::DesktopApp::has_open_modal));
    workspace.update(visual, |w, cx| w.set_rename_text("Bossing", cx));
    click(visual, "atlas-loadout-rename-save");
    assert_eq!(snapshot(&app, visual).tree.loadouts[1].name, "Bossing");

    click(visual, "atlas-loadout-0");
    let switched = snapshot(&app, visual);
    assert_eq!(switched.tree.active_loadout, 0);
    assert_eq!(switched.points.used, 1);

    let menu = visual.update(|_, _| loadout_menu(Game::Poe1, 1, 2, &workspace.downgrade()));
    assert!(run(&menu, "Delete", visual).is_ok());
    settle(visual);
    assert_eq!(snapshot(&app, visual).tree.loadouts.len(), 1);
    let last = visual.update(|_, _| loadout_menu(Game::Poe1, 0, 1, &workspace.downgrade()));
    assert!(entry(&last, "Delete").is_ok_and(rubigo::MenuItem::is_disabled));
}

#[gpui::test]
fn the_variant_select_switches_the_tree_and_search_steps_matches(cx: &mut TestAppContext) {
    let Some((shell, workspace)) = open_new_tree("atlas_window_variant", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);
    click_node(&app, visual, START_NEIGHBOR_A);

    let select = workspace.read_with(visual, |w, _| w.variant_select.clone());
    select.update(visual, |_, cx| cx.emit(SelectEvent::Change(1)));
    settle(visual);
    let ruthless = snapshot(&app, visual);
    assert_eq!(ruthless.tree.variant, AtlasVariant::Ruthless);
    assert_eq!(
        ruthless.totals.stats.first().map(|line| line.text.as_str()),
        Some("1% increased Maps found in your Maps")
    );
    let label = select.read_with(visual, |s, _| s.selected_label().map(str::to_owned));
    assert_eq!(label.as_deref(), Some("3.30 Ruthless"));

    let input = workspace.read_with(visual, |w, _| w.search_input().clone());
    input.update(visual, |input, cx| input.set_text("Breach", cx));
    input.update(visual, |_, cx| cx.emit(rubigo::TextInputEvent::Change));
    settle(visual);
    let (matches, current) = workspace.read_with(visual, |w, _| {
        let (matches, current) = w.search_matches();
        (matches.to_vec(), current)
    });
    assert_ne!(matches, [] as [u32; 0]);
    assert_eq!(current, None);
    input.update(visual, |_, cx| cx.emit(rubigo::TextInputEvent::Submit));
    settle(visual);
    let current = workspace.read_with(visual, |w, _| w.search_matches().1);
    assert_eq!(current, matches.first().copied());
}

#[gpui::test]
fn the_panel_of_the_atlas_shares_its_state_with_the_passive_tree(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_shell("atlas_window_panel", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);
    show_atlas_tree(&app, visual);
    click(visual, "tree-panel-toggle");
    settle(visual);
    assert!(visual.debug_bounds("atlas-sidebar").is_none());
    let remembered = app.read_with(visual, |app, cx| {
        app.session().read(cx).build_session().tree_panel_open()
    });
    assert!(!remembered);

    // The search shortcut needs the panel.
    visual.simulate_keystrokes("secondary-f");
    settle(visual);
    assert!(visual.debug_bounds("atlas-sidebar").is_some());
    let focused = app.update_in(visual, |app, window, cx| {
        let search = app.atlas_workspace().read(cx).search_input().clone();
        search.focus_handle(cx).is_focused(window)
    });
    assert!(focused);
}

#[gpui::test]
fn the_atlas_search_steps_both_ways(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_shell("atlas_window_search", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);
    show_atlas_tree(&app, visual);
    let workspace = app.read_with(visual, |app, _| app.atlas_workspace().clone());
    visual.simulate_keystrokes("secondary-f");
    visual.simulate_input("shrine");
    settle(visual);
    let state = |visual: &gpui::VisualTestContext| {
        workspace.read_with(visual, |workspace, _| {
            let (matches, current) = workspace.search_matches();
            (matches.to_vec(), current)
        })
    };
    let matches = state(visual).0;
    assert!(matches.len() > 1);
    click(visual, "tree-search-previous");
    assert_eq!(state(visual).1, matches.last().copied());
    click(visual, "tree-search-next");
    assert_eq!(state(visual).1, matches.first().copied());
}
