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

/// A stat row goes to a stat far down the Calcs grid: the grid scrolls it into view and outlines
/// it for a moment.
#[gpui::test]
fn a_stat_row_scrolls_to_the_stat_and_outlines_it(cx: &mut gpui::TestAppContext) {
    let Some(mut shell) = open_items("switcher_stats", ITEMS_XML, cx) else {
        return;
    };
    let calcs = shell.app.read_with(shell.cx, |app, _| app.calcs().clone());
    let entries = shell.cx.update(|_, cx| calcs.read(cx).stat_entries(cx));
    // The last stat whose label is plain words and no other stat has.
    let target = entries
        .iter()
        .rev()
        .find(|entry| {
            let label = &entry.stat.label;
            label.chars().all(|c| c.is_ascii_alphabetic() || c == ' ')
                && entries.iter().filter(|e| e.stat.label == *label).count() == 1
        })
        .map(|entry| entry.stat.clone());
    assert!(
        target.is_some(),
        "a stat has a plain, unique label: {entries:?}"
    );
    let Some(target) = target else {
        return;
    };

    run_switcher(&format!("is:stat {}", target.label), "enter", shell.cx);
    assert_eq!(active_tab(&mut shell), Some(TabId::Calcs));
    let flashed = calcs.read_with(shell.cx, |calcs, _| calcs.flashed_stat().cloned());
    assert_eq!(flashed.as_ref(), Some(&target));
    let outline = shell.cx.debug_bounds("calcs-stat-flash");
    let window = shell.cx.update(|window, _| window.viewport_size());
    assert!(
        outline
            .is_some_and(|bounds| bounds.bottom() > gpui::px(0.) && bounds.top() < window.height),
        "the stat is in view: {outline:?} in {window:?}"
    );

    shell
        .cx
        .executor()
        .advance_clock(std::time::Duration::from_secs(2));
    shell.cx.run_until_parked();
    let flashed = calcs.read_with(shell.cx, |calcs, _| calcs.flashed_stat().cloned());
    assert_eq!(flashed, None, "the outline goes away");
}
