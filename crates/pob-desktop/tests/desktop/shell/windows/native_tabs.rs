use gpui::{Action, Keystroke, SystemWindowTab, SystemWindowTabController, TestAppContext};
use pob_core::Game;
use pob_desktop::actions::{
    MergeAllWindows, MoveTabToNewWindow, SelectLastWindowTab, SelectWindowTab1, SelectWindowTab2,
    SelectWindowTab3, SelectWindowTab4, SelectWindowTab5, SelectWindowTab6, SelectWindowTab7,
    SelectWindowTab8, ShowAllTabs, ShowNextTab, ShowPreviousTab,
};
use pob_desktop::{StartupBuild, TabId};

use crate::support::app::{init_app, new_fixture, open_app_window, open_shell, write_both_games};

#[gpui::test]
fn native_tab_actions_dispatch_on_the_shell(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("native_tab_actions") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_, _, visual) = open_shell(&fixture, data_dir, cx);
    let commands: [&dyn Action; 14] = [
        &ShowNextTab,
        &ShowPreviousTab,
        &MergeAllWindows,
        &MoveTabToNewWindow,
        &ShowAllTabs,
        &SelectWindowTab1,
        &SelectWindowTab2,
        &SelectWindowTab3,
        &SelectWindowTab4,
        &SelectWindowTab5,
        &SelectWindowTab6,
        &SelectWindowTab7,
        &SelectWindowTab8,
        &SelectLastWindowTab,
    ];
    let shortcuts: [(&str, &dyn Action); 14] = [
        ("ctrl-tab", &ShowNextTab),
        ("cmd-}", &ShowNextTab),
        ("ctrl-shift-tab", &ShowPreviousTab),
        ("cmd-{", &ShowPreviousTab),
        ("cmd-|", &ShowAllTabs),
        ("cmd-1", &SelectWindowTab1),
        ("cmd-2", &SelectWindowTab2),
        ("cmd-3", &SelectWindowTab3),
        ("cmd-4", &SelectWindowTab4),
        ("cmd-5", &SelectWindowTab5),
        ("cmd-6", &SelectWindowTab6),
        ("cmd-7", &SelectWindowTab7),
        ("cmd-8", &SelectWindowTab8),
        ("cmd-9", &SelectLastWindowTab),
    ];

    visual.update(|window, cx| {
        let keymap = cx.key_bindings();
        let keymap = keymap.borrow();
        let contexts = window.context_stack();
        for (key, action) in shortcuts {
            let Ok(keystroke) = Keystroke::parse(key) else {
                unreachable!("invalid test shortcut: {key}");
            };
            let (matches, pending) = keymap.bindings_for_input(&[keystroke], &contexts);
            assert!(!pending, "{key} must resolve without more keystrokes");
            assert_eq!(
                matches.first().map(|binding| binding.action().name()),
                Some(action.name()),
                "{key}",
            );
        }

        for action in commands {
            assert!(window.is_action_available(action, cx), "{}", action.name());
            window.dispatch_action(action.boxed_clone(), cx);
        }
    });
    visual.run_until_parked();
}

#[gpui::test]
fn native_tab_shortcuts_switch_in_both_directions(cx: &mut TestAppContext) {
    let steps = [
        (2, "ctrl-tab", 0),
        (0, "cmd-}", 1),
        (1, "ctrl-shift-tab", 0),
        (0, "cmd-{", 2),
    ];
    assert_tab_steps("native_tab_shortcuts", &steps, cx);
}

#[gpui::test]
fn cmd_number_selects_the_window_tab_of_the_number(cx: &mut TestAppContext) {
    // Cmd+9 selects the last tab, and a number past the last tab does nothing.
    let steps = [
        (2, "cmd-1", 0),
        (0, "cmd-3", 2),
        (2, "cmd-2", 1),
        (1, "cmd-4", 1),
        (1, "cmd-8", 1),
        (1, "cmd-9", 2),
    ];
    assert_tab_steps("native_tab_numbers", &steps, cx);
}

/// Opens a tab group of three windows. For each `(from, key, to)` step, presses `key` in window
/// `from` and checks that window `to` is active.
fn assert_tab_steps(label: &str, steps: &[(usize, &str, usize)], cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture(label) else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let _ = init_app(&fixture, data_dir, cx);
    let handles: [_; 3] = std::array::from_fn(|_| {
        let (_, _, visual) = open_app_window(Game::Poe1, StartupBuild::New, cx);
        visual.update(|window, _| window.window_handle())
    });

    // The GPUI test platform has no native tab groups.
    cx.update(|cx| {
        let tabs = handles.map(|handle| SystemWindowTab::new("pobrs".into(), handle));
        SystemWindowTabController::sync_tab_group(cx, tabs.into());
    });

    for &(from, key, to) in steps {
        cx.simulate_keystrokes(handles[from], key);
        assert_eq!(
            cx.read(gpui::App::active_window),
            Some(handles[to]),
            "{key}"
        );
    }
}

#[gpui::test]
fn cmd_number_in_a_lone_window_keeps_the_app_tab(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("native_tab_numbers_alone") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);
    let window = visual.update(|window, _| window.window_handle());

    // Cmd+number selects window tabs; the app tabs keep the upstream Ctrl+number keys.
    let before = app.read_with(visual, |app, _| app.active_tab());
    for key in ["cmd-1", "cmd-2", "cmd-9"] {
        visual.simulate_keystrokes(key);
        assert_eq!(
            app.read_with(visual, |app, _| app.active_tab()),
            before,
            "{key}"
        );
        assert_eq!(
            visual.update(|_, cx| cx.active_window()),
            Some(window),
            "{key}"
        );
    }
    visual.simulate_keystrokes("ctrl-2");
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tab()),
        Some(TabId::Skills)
    );
}
