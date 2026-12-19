//! The `Diffs hidden` chip on every tab, for a build that saved hidden stat changes.

use gpui::{Modifiers, TestAppContext};

use crate::tabs::TabId;
use crate::tabs::test_shell::{TestShell, open_test_shell};

const CHIP: &str = "diffs-hidden-chip";

fn show(shell: &mut TestShell<'_>, tab: TabId) {
    shell
        .app
        .update(shell.cx, |app, cx| app.select_tab(tab, cx));
    shell.cx.run_until_parked();
}

/// Hides the item stat changes, as a build that saved them hidden does.
fn hide_item_diffs(shell: &mut TestShell<'_>) {
    shell.session.update(
        shell.cx,
        crate::session::SessionController::toggle_item_stat_differences,
    );
    shell.cx.run_until_parked();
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
fn the_chip_shows_hidden_item_stat_changes_again_on_each_tab(cx: &mut TestAppContext) {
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
    ];
    for tab in tabs {
        show(&mut shell, tab);
        assert!(item_diffs(&mut shell), "{tab:?} starts with the changes");
        assert!(!chip_shows(&mut shell));

        hide_item_diffs(&mut shell);
        assert!(!item_diffs(&mut shell));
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
fn the_tree_tab_has_its_own_stat_changes(cx: &mut TestAppContext) {
    let Some(mut shell) = open_test_shell("stat_diffs_tree", (1512., 827.), cx) else {
        return;
    };
    show(&mut shell, TabId::Tree);
    let tree = shell
        .app
        .read_with(shell.cx, |app, _| app.tree_tab().clone());
    tree.update(shell.cx, crate::tabs::tree::TreeTab::toggle_show_diffs);
    shell.cx.run_until_parked();
    assert!(!tree_diffs(&mut shell));
    assert!(item_diffs(&mut shell), "the item toggle stays");
    assert!(chip_shows(&mut shell));

    show(&mut shell, TabId::Notes);
    assert!(
        !chip_shows(&mut shell),
        "the other tabs show the item changes"
    );
}
