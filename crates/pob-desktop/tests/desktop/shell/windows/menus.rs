//! The macOS menus and window keys: Cmd keys follow macOS, and the upstream Ctrl keys stay.

use gpui::{Action, Keystroke, TestAppContext, VisualTestContext};
use pob_desktop::actions::{
    CloseWindow, Hide, HideOthers, Minimize, ToggleFullScreen, Undo, ZoomWindow, in_text_control,
};
use pob_desktop::tabs::tree::ManageTrees;
use pob_desktop::windows::menus;

use crate::shell::{level_and_history, open_dirty_shell, open_shell, write_both_games};
use crate::support::app::new_fixture;

/// The action of the first binding of `key` in the focused context.
fn bound_action(key: &'static str, visual: &mut VisualTestContext) -> Option<&'static str> {
    visual.update(|window, cx| {
        let keystroke = Keystroke::parse(key).ok()?;
        let keymap = cx.key_bindings();
        let keymap = keymap.borrow();
        let (matches, _) = keymap.bindings_for_input(&[keystroke], &window.context_stack());
        matches.first().map(|binding| binding.action().name())
    })
}

#[test]
fn the_menu_bar_has_the_standard_macos_menus() {
    let names: Vec<String> = menus::menus()
        .into_iter()
        .map(|menu| menu.name.to_string())
        .collect();
    assert_eq!(names, ["pobrs", "File", "Edit", "View", "Window"]);
}

#[gpui::test]
fn cmd_keys_follow_macos_and_ctrl_m_manages_trees(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("macos_window_keys") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_, _, visual) = open_shell(&fixture, data_dir, cx);
    let keys: [(&str, &dyn Action); 6] = [
        ("cmd-m", &Minimize),
        ("cmd-w", &CloseWindow),
        ("cmd-h", &Hide),
        ("alt-cmd-h", &HideOthers),
        ("ctrl-cmd-f", &ToggleFullScreen),
        ("ctrl-m", &ManageTrees),
    ];
    for (key, action) in keys {
        assert_eq!(bound_action(key, visual), Some(action.name()), "{key}");
    }
    visual.update(|window, cx| {
        let actions: [&dyn Action; 4] = [&Minimize, &ZoomWindow, &ToggleFullScreen, &CloseWindow];
        for action in actions {
            assert!(window.is_action_available(action, cx), "{}", action.name());
        }
    });
}

#[gpui::test]
fn cmd_w_asks_before_it_closes_a_dirty_window(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("macos_cmd_w") else {
        return;
    };
    let (app, _, visual) = open_dirty_shell(&fixture, cx);
    visual.simulate_keystrokes("cmd-w");
    visual.run_until_parked();
    assert!(app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
}

#[gpui::test]
fn the_undo_item_edits_the_focused_text_field_and_else_the_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("macos_menu_undo") else {
        return;
    };
    let (_, session, visual) = open_dirty_shell(&fixture, cx);
    visual.simulate_keystrokes("cmd-f");
    visual.run_until_parked();
    assert!(visual.update(|window, _| in_text_control(window)));
    visual.dispatch_action(Undo);
    visual.run_until_parked();
    assert_eq!(level_and_history(&session, visual), (42, true, false));

    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(!visual.update(|window, _| in_text_control(window)));
    visual.dispatch_action(Undo);
    visual.run_until_parked();
    assert_eq!(level_and_history(&session, visual), (1, false, true));
}
