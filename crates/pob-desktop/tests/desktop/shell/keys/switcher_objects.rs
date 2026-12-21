//! The rows of the active build in the quick switcher: each goes to its tab and selects its
//! socket group, item, passive, or configuration option.

use pob_desktop::TabId;
use pob_desktop::tabs::skills::SkillsTab;

use super::run_switcher;
use crate::items::{ITEMS_XML, ItemsShell, open_items};

fn active_tab(shell: &mut ItemsShell<'_>) -> Option<TabId> {
    shell.app.read_with(shell.cx, |app, _| app.active_tab())
}

/// The text of the search of the Configuration tab.
fn config_search(shell: &mut ItemsShell<'_>) -> String {
    let app = shell.app.clone();
    shell.cx.update(|_, cx| {
        app.read(cx)
            .config_tab()
            .read(cx)
            .search()
            .read(cx)
            .text()
            .to_string()
    })
}

#[gpui::test]
fn build_rows_go_to_their_tab_and_select_their_object(cx: &mut gpui::TestAppContext) {
    let Some(mut shell) = open_items("switcher_objects", ITEMS_XML, cx) else {
        return;
    };
    let skills = shell
        .app
        .read_with(shell.cx, |app, _| app.skills_tab().clone());
    skills.update(shell.cx, |skills, cx| {
        skills.paste_group("Label: Pasted\r\nArc 20/20  1\r\n", cx);
    });
    shell.cx.run_until_parked();
    let pasted = shell.build().and_then(|build| {
        build
            .skills
            .iter()
            .position(|group| group.display_label == "Pasted")
    });
    assert!(pasted.is_some(), "the pasted group is in the build");
    shell
        .app
        .update(shell.cx, |app, cx| app.select_tab(TabId::Tree, cx));
    shell.cx.run_until_parked();

    run_switcher("is:skill pasted", "enter", shell.cx);
    assert_eq!(active_tab(&mut shell), Some(TabId::Skills));
    assert_eq!(
        skills.read_with(shell.cx, SkillsTab::selected_group_index),
        pasted
    );

    run_switcher("is:item doom bite", "enter", shell.cx);
    assert_eq!(active_tab(&mut shell), Some(TabId::Items));
    let display = shell.build().and_then(|build| build.display_item);
    assert!(display.is_some_and(|item| item.saved_id == Some(1)));

    run_switcher("is:passive brute", "enter", shell.cx);
    assert_eq!(active_tab(&mut shell), Some(TabId::Tree));

    // A configuration row shows its option alone: the search of the tab has the label.
    let label = config_search(&mut shell);
    assert_eq!(label, "");
    run_switcher("is:config", "enter", shell.cx);
    assert_eq!(active_tab(&mut shell), Some(TabId::Configuration));
    let label = config_search(&mut shell);
    assert!(!label.is_empty(), "the search has the label of the option");
}
