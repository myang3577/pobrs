//! Ctrl/Cmd+D and the `Diffs hidden` chip on every tab.

use gpui::{Modifiers, TestAppContext};

use crate::tabs::TabId;
use crate::tabs::test_shell::{TestShell, open_test_shell};

const CHIP: &str = "diffs-hidden-chip";

fn show(shell: &mut TestShell<'_>, tab: TabId) {
    shell
        .app
        .update(shell.cx, |app, cx| app.select_tab(tab, cx));
    shell.cx.run_until_parked();
    // Ctrl+D is not a key of the text fields that a tab focuses.
    shell.cx.update(gpui::Window::blur);
    shell.cx.run_until_parked();
}

/// Opens the shell on the Items tab, whose item changes Ctrl/Cmd+D toggles.
fn open_on_items<'a>(name: &str, cx: &'a mut TestAppContext) -> Option<TestShell<'a>> {
    let mut shell = open_test_shell(name, (1512., 827.), cx)?;
    show(&mut shell, TabId::Items);
    Some(shell)
}

fn item_diffs(shell: &mut TestShell<'_>) -> bool {
    shell.session.read_with(shell.cx, |session, _| {
        session
            .build()
            .is_some_and(|build| build.view_state.show_item_stat_differences)
    })
}

fn tree_diffs(shell: &mut TestShell<'_>) -> bool {
    shell.session.read_with(shell.cx, |session, _| {
        session
            .build()
            .is_some_and(|build| build.view_state.tree_view.show_stat_differences)
    })
}

fn chip_shows(shell: &mut TestShell<'_>) -> bool {
    shell.cx.debug_bounds(CHIP).is_some()
}

#[gpui::test]
fn ctrl_d_hides_the_item_stat_changes_on_each_tab_and_the_chip_shows_them_again(
    cx: &mut TestAppContext,
) {
    let Some(mut shell) = open_test_shell("stat_diffs_tabs", (1512., 827.), cx) else {
        return;
    };
    let tabs = [
        TabId::Skills,
        TabId::Items,
        TabId::Calcs,
        TabId::Configuration,
        TabId::Notes,
        TabId::Party,
        TabId::ImportExport,
        TabId::Compare,
        TabId::Preview,
    ];
    for tab in tabs {
        show(&mut shell, tab);
        assert!(item_diffs(&mut shell), "{tab:?} starts with the changes");
        assert!(!chip_shows(&mut shell));

        shell.press("ctrl-d");
        assert!(!item_diffs(&mut shell), "Ctrl+D hides them on {tab:?}");
        assert!(chip_shows(&mut shell), "the chip shows on {tab:?}");
        assert!(tree_diffs(&mut shell), "the tree toggle stays");

        let chip = shell.cx.debug_bounds(CHIP);
        assert!(chip.is_some());
        if let Some(chip) = chip {
            shell.cx.simulate_click(chip.center(), Modifiers::none());
        }
        shell.cx.run_until_parked();
        assert!(
            item_diffs(&mut shell),
            "the chip shows them again on {tab:?}"
        );
        assert!(!chip_shows(&mut shell));
    }
}

#[gpui::test]
fn ctrl_d_on_the_tree_tab_hides_the_node_stat_changes(cx: &mut TestAppContext) {
    let Some(mut shell) = open_test_shell("stat_diffs_tree", (1512., 827.), cx) else {
        return;
    };
    show(&mut shell, TabId::Tree);
    shell.press("ctrl-d");
    assert!(!tree_diffs(&mut shell));
    assert!(item_diffs(&mut shell), "the item toggle stays");
    assert!(chip_shows(&mut shell));

    show(&mut shell, TabId::Notes);
    assert!(
        !chip_shows(&mut shell),
        "the other tabs show the item changes"
    );
}

/// The platform repeats the key-down of a held key with no key-up between; the repeats do not
/// toggle again.
#[cfg(not(target_os = "macos"))]
#[gpui::test]
fn a_held_ctrl_d_toggles_the_stat_changes_once(cx: &mut TestAppContext) {
    let Some(mut shell) = open_on_items("stat_diffs_held", cx) else {
        return;
    };
    shell.cx.simulate_keystrokes("ctrl-d ctrl-d ctrl-d");
    shell.cx.run_until_parked();
    assert!(!item_diffs(&mut shell), "the repeats do not toggle back");

    shell.press("ctrl-d");
    assert!(
        !item_diffs(&mut shell),
        "a key-down before the release still repeats"
    );
    shell.press("ctrl-d");
    assert!(item_diffs(&mut shell), "a new press toggles");
}

/// `AppKit` marks the key-down events of a held key as repeats; they do not toggle again.
#[cfg(target_os = "macos")]
#[gpui::test]
fn a_held_cmd_d_toggles_the_stat_changes_once(cx: &mut TestAppContext) {
    let Some(mut shell) = open_on_items("stat_diffs_held", cx) else {
        return;
    };
    shell.cx.simulate_keystrokes("cmd-d");
    for _ in 0..3 {
        shell
            .cx
            .update(|_, cx| crate::key_repeat::mark_next_repeat(cx));
        shell.cx.simulate_keystrokes("cmd-d");
    }
    shell.cx.run_until_parked();
    assert!(!item_diffs(&mut shell), "the repeats do not toggle back");
}

/// macOS sends no key-up for a key pressed with Cmd: two taps of D with Cmd held are two presses.
#[cfg(target_os = "macos")]
#[gpui::test]
fn a_second_tap_of_cmd_d_with_cmd_held_toggles_again(cx: &mut TestAppContext) {
    let Some(mut shell) = open_on_items("stat_diffs_cmd_held", cx) else {
        return;
    };
    shell.cx.simulate_keystrokes("cmd-d");
    shell.cx.run_until_parked();
    assert!(!item_diffs(&mut shell), "the first tap toggles");
    shell.cx.simulate_keystrokes("cmd-d");
    shell.cx.run_until_parked();
    assert!(item_diffs(&mut shell), "the second tap toggles back");
}
