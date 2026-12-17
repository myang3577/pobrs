//! Regression tests for Skills tab editing, imbued supports, ranking, and shortcuts.

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};
use pob_app::{PatchField, SkillGroupUpdate};
use pob_desktop::WorkbenchStore;
use pob_workbench::views::skill_views::SkillGroupView;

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

fn read_group<T>(
    store: &Entity<WorkbenchStore>,
    group: usize,
    visual: &VisualTestContext,
    read: impl FnOnce(&SkillGroupView) -> T,
) -> Option<T> {
    store.read_with(visual, |s, _| {
        s.build().and_then(|b| b.skills.get(group)).map(read)
    })
}

fn gem_level(
    store: &Entity<WorkbenchStore>,
    group: usize,
    gem: usize,
    visual: &VisualTestContext,
) -> Option<u32> {
    read_group(store, group, visual, |g| {
        g.gems.get(gem).and_then(|x| x.level)
    })
    .flatten()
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

    assert_eq!(
        read_group(&store, g0, visual, |g| g.label.clone())
            .flatten()
            .as_deref(),
        Some("Main")
    );
    assert_eq!(
        read_group(&store, g1, visual, |g| g.label.clone()).flatten(),
        None
    );

    // Edit Group 0 Gem 1 level without pressing Enter, then click empty Group 2 (row truncation).
    click_row(g0, MouseButton::Left, Modifiers::none(), visual);
    click_selector("skills-gem-level-1", visual);
    visual.simulate_keystrokes("secondary-a");
    visual.simulate_input("15");
    click_row(g2, MouseButton::Left, Modifiers::none(), visual);
    let _ = visual.refresh();
    visual.run_until_parked();

    assert_eq!(gem_level(&store, g0, 1, visual), Some(15));
    assert_eq!(read_group(&store, g2, visual, |g| g.gems.len()), Some(0));
}

#[gpui::test]
fn picking_imbued_support_after_clearing_filter_replaces_existing_support(cx: &mut TestAppContext) {
    let Some((_fixture, _app, store, visual)) = open_skills_tab("skills_imbued_replace", cx) else {
        return;
    };

    add_new_group(visual, Some("a r c enter"));
    let gi = store.read_with(visual, |s, _| s.build().map_or(0, |b| b.skills.len()) - 1);

    // Assign a slot so Imbued Support is enabled.
    store.update(visual, |s, cx| {
        s.update_skill_group(
            gi,
            SkillGroupUpdate {
                slot: PatchField::Set("Body Armour".to_owned()),
                ..SkillGroupUpdate::default()
            },
            cx,
        );
    });
    visual.run_until_parked();
    let _ = visual.refresh();

    // Pick the first imbuable support from the dropdown.
    let assert_imbued = |expected: Option<&str>, visual: &mut VisualTestContext| {
        let _ = visual.refresh();
        visual.run_until_parked();
        let actual = read_group(&store, gi, visual, |g| g.imbued_support.clone()).flatten();
        assert_eq!(actual.as_deref(), expected);
    };

    click_selector("skills-imbued-input", visual);
    let _ = visual.refresh();
    click_selector("skills-imbued-opt-0", visual);
    assert_imbued(Some("Controlled Destruction Support"), visual);

    // Focus the imbued field, clear the filter text to show all options, and click the second one.
    click_selector("skills-imbued-input", visual);
    visual.simulate_keystrokes("secondary-a backspace");
    visual.run_until_parked();
    let _ = visual.refresh();
    click_selector("skills-imbued-opt-1", visual);
    assert_imbued(Some("Spell Echo Support"), visual);

    // Clearing the input and blurring without picking still removes the imbued support.
    click_selector("skills-imbued-input", visual);
    visual.simulate_keystrokes("secondary-a backspace");
    visual.run_until_parked();
    click_selector("skills-group-label", visual);
    assert_imbued(None, visual);
}
