use gpui::{Action, Keystroke, SystemWindowTab, SystemWindowTabController, TestAppContext};
use pob_core::Game;
use pob_desktop::StartupBuild;
use pob_desktop::actions::{
    MergeAllWindows, MoveTabToNewWindow, ShowAllTabs, ShowNextTab, ShowPreviousTab,
};

use crate::support::{init_app, new_fixture, open_app_window, open_shell, write_both_games};

#[gpui::test]
fn native_tab_actions_dispatch_on_the_shell(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("native_tab_actions") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_, _, visual) = open_shell(&fixture, data_dir, cx);
    let commands: [&dyn Action; 5] = [
        &ShowNextTab,
        &ShowPreviousTab,
        &MergeAllWindows,
        &MoveTabToNewWindow,
        &ShowAllTabs,
    ];
    let shortcuts: [(&str, &dyn Action); 5] = [
        ("ctrl-tab", &ShowNextTab),
        ("cmd-}", &ShowNextTab),
        ("ctrl-shift-tab", &ShowPreviousTab),
        ("cmd-{", &ShowPreviousTab),
        ("cmd-|", &ShowAllTabs),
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
    let Some(fixture) = new_fixture("native_tab_shortcuts") else {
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

    let steps = [
        (2, "ctrl-tab", 0),
        (0, "cmd-}", 1),
        (1, "ctrl-shift-tab", 0),
        (0, "cmd-{", 2),
    ];
    for (from, key, to) in steps {
        cx.simulate_keystrokes(handles[from], key);
        assert_eq!(
            cx.read(gpui::App::active_window),
            Some(handles[to]),
            "{key}"
        );
    }
}
