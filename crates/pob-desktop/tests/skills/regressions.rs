//! Regression tests for Skills tab editing, imbued supports, ranking, and shortcuts.

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};
use pob_desktop::WorkbenchStore;

use crate::fixture::{click_row, click_selector};
use crate::open_skills_tab;

fn add_new_group(visual: &mut VisualTestContext, first_gem_keys: Option<&str>) {
    click_selector("skills-new-btn", visual);
    let _ = visual.refresh();
    visual.run_until_parked();
    if let Some(keys) = first_gem_keys {
        visual.simulate_keystrokes(keys);
        visual.run_until_parked();
    }
}

fn gem_level(
    store: &Entity<WorkbenchStore>,
    group: usize,
    gem: usize,
    visual: &VisualTestContext,
) -> Option<u32> {
    store.read_with(visual, |s, _| {
        s.build()
            .and_then(|b| b.skills.get(group))
            .and_then(|g| g.gems.get(gem))
            .and_then(|g| g.level)
    })
}

fn group_label(
    store: &Entity<WorkbenchStore>,
    group: usize,
    visual: &VisualTestContext,
) -> Option<String> {
    store.read_with(visual, |s, _| {
        s.build()
            .and_then(|b| b.skills.get(group))
            .and_then(|g| g.label.clone())
    })
}

#[gpui::test]
fn switching_socket_groups_commits_pending_label_and_level_to_origin_group(
    cx: &mut TestAppContext,
) {
    let Some((_fixture, _app, store, visual)) = open_skills_tab("skills_group_switch_edits", cx)
    else {
        return;
    };

    // Group 0: Arc + Spell Echo Support (both default level 20).
    add_new_group(visual, Some("a r c enter"));
    click_selector("gem-select-slot-1", visual);
    visual.simulate_keystrokes("s p e l l enter");
    visual.run_until_parked();

    // Group 1: Fireball (also default level 20 — matching target value).
    add_new_group(visual, Some("f i r e enter"));

    // Group 2: empty (fewer rows than Group 0 so switching truncates rows).
    add_new_group(visual, None);

    let count = store.read_with(visual, |s, _| s.build().map_or(0, |b| b.skills.len()));
    assert!(count >= 3);
    let (g0, g1, g2) = (count - 3, count - 2, count - 1);

    assert_eq!(gem_level(&store, g0, 0, visual), Some(20));
    assert_eq!(gem_level(&store, g1, 0, visual), Some(20));

    // Edit Group 0 Gem 0 level to 21 without pressing Enter, then click Group 1.
    click_row(g0, MouseButton::Left, Modifiers::none(), visual);
    click_selector("skills-gem-level-0", visual);
    visual.simulate_keystrokes("secondary-a");
    visual.simulate_input("21");
    click_row(g1, MouseButton::Left, Modifiers::none(), visual);
    let _ = visual.refresh();
    visual.run_until_parked();

    assert_eq!(gem_level(&store, g0, 0, visual), Some(21));
    assert_eq!(gem_level(&store, g1, 0, visual), Some(20));

    // Edit Group 0 label without pressing Enter, then click Group 1.
    click_row(g0, MouseButton::Left, Modifiers::none(), visual);
    click_selector("skills-group-label", visual);
    visual.simulate_input("Main");
    click_row(g1, MouseButton::Left, Modifiers::none(), visual);
    let _ = visual.refresh();
    visual.run_until_parked();

    assert_eq!(group_label(&store, g0, visual).as_deref(), Some("Main"));
    assert_eq!(group_label(&store, g1, visual), None);

    // Edit Group 0 Gem 1 level without pressing Enter, then click empty Group 2 (row truncation).
    click_row(g0, MouseButton::Left, Modifiers::none(), visual);
    click_selector("skills-gem-level-1", visual);
    visual.simulate_keystrokes("secondary-a");
    visual.simulate_input("15");
    click_row(g2, MouseButton::Left, Modifiers::none(), visual);
    let _ = visual.refresh();
    visual.run_until_parked();

    assert_eq!(gem_level(&store, g0, 1, visual), Some(15));
    let g2_gems = store.read_with(visual, |s, _| {
        s.build()
            .and_then(|b| b.skills.get(g2))
            .map_or(0, |g| g.gems.len())
    });
    assert_eq!(g2_gems, 0);
}
