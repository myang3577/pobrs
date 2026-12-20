//! Regression tests for Skills tab editing, imbued supports, ranking, and shortcuts.

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};
use pob_build::{PatchField, SkillGroupUpdate};
use pob_desktop::SessionController;
use pob_session::views::skill_views::SkillGroupView;

use super::fixture::{click_row, click_selector, press_selector_now};
use super::open_skills_tab;

fn add_new_group(
    session: &Entity<SessionController>,
    visual: &mut VisualTestContext,
    first_gem_keys: Option<&str>,
) -> usize {
    click_selector("skills-new-btn", visual);
    let _ = visual.refresh();
    visual.run_until_parked();
    if let Some(keys) = first_gem_keys {
        visual.simulate_keystrokes(keys);
        visual.run_until_parked();
    }
    session.read_with(visual, |s, _| s.build().map_or(0, |b| b.skills.len()) - 1)
}

fn read_group<T>(
    session: &Entity<SessionController>,
    group: usize,
    visual: &VisualTestContext,
    read: impl FnOnce(&SkillGroupView) -> T,
) -> Option<T> {
    session.read_with(visual, |s, _| {
        s.build().and_then(|b| b.skills.get(group)).map(read)
    })
}

fn gem_level(
    session: &Entity<SessionController>,
    group: usize,
    gem: usize,
    visual: &VisualTestContext,
) -> Option<u32> {
    read_group(session, group, visual, |g| {
        g.gems.get(gem).and_then(|x| x.level)
    })
    .flatten()
}

#[gpui::test]
fn switching_socket_groups_commits_pending_label_and_level_to_origin_group(
    cx: &mut TestAppContext,
) {
    let Some((_fixture, _app, session, visual)) = open_skills_tab("skills_group_switch_edits", cx)
    else {
        return;
    };

    // Group 0: Arc + Spell Echo Support (both default level 20).
    let g0 = add_new_group(&session, visual, Some("a r c enter"));
    click_selector("gem-select-slot-1", visual);
    visual.simulate_keystrokes("s p e l l enter");
    visual.run_until_parked();

    // Group 1: Fireball (also default level 20 — matching target value).
    let g1 = add_new_group(&session, visual, Some("f i r e enter"));

    // Group 2: empty (fewer rows than Group 0 so switching truncates rows).
    let g2 = add_new_group(&session, visual, None);

    assert_eq!(gem_level(&session, g0, 0, visual), Some(20));
    assert_eq!(gem_level(&session, g1, 0, visual), Some(20));

    // Edit Group 0 Gem 0 level to 21 without pressing Enter, then click Group 1.
    click_row(g0, MouseButton::Left, Modifiers::none(), visual);
    click_selector("skills-gem-level-0", visual);
    visual.simulate_keystrokes("secondary-a");
    visual.simulate_input("21");
    click_row(g1, MouseButton::Left, Modifiers::none(), visual);
    let _ = visual.refresh();
    visual.run_until_parked();

    assert_eq!(gem_level(&session, g0, 0, visual), Some(21));
    assert_eq!(gem_level(&session, g1, 0, visual), Some(20));

    // Edit Group 0 label without pressing Enter, then click Group 1.
    click_row(g0, MouseButton::Left, Modifiers::none(), visual);
    click_selector("skills-group-label", visual);
    visual.simulate_input("Main");
    click_row(g1, MouseButton::Left, Modifiers::none(), visual);
    let _ = visual.refresh();
    visual.run_until_parked();

    assert_eq!(
        read_group(&session, g0, visual, |g| g.label.clone())
            .flatten()
            .as_deref(),
        Some("Main")
    );
    assert_eq!(
        read_group(&session, g1, visual, |g| g.label.clone()).flatten(),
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

    assert_eq!(gem_level(&session, g0, 1, visual), Some(15));
    assert_eq!(read_group(&session, g2, visual, |g| g.gems.len()), Some(0));
}

#[gpui::test]
fn picking_imbued_support_after_clearing_filter_replaces_existing_support(cx: &mut TestAppContext) {
    let Some((_fixture, _app, session, visual)) = open_skills_tab("skills_imbued_replace", cx)
    else {
        return;
    };

    let gi = add_new_group(&session, visual, Some("a r c enter"));

    // Assign a slot so Imbued Support is enabled.
    session.update(visual, |s, cx| {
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
        let actual = read_group(&session, gi, visual, |g| g.imbued_support.clone()).flatten();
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

    // Up and Down move through the suggestions, and Enter picks the highlighted one.
    click_selector("skills-imbued-input", visual);
    visual.simulate_keystrokes("down down up down enter");
    assert_imbued(Some("Spell Echo Support"), visual);
}

#[gpui::test]
fn gem_picker_clears_stale_dps_marks_and_order_after_build_edit(cx: &mut TestAppContext) {
    let Some((_fixture, _app, session, visual)) = open_skills_tab("skills_stale_ranking", cx)
    else {
        return;
    };

    // Group with Arc (Lightning spell): Controlled Destruction (+50%) ranks first,
    // Spell Echo (+20%) second.
    let _ = add_new_group(&session, visual, Some("a r c enter"));
    click_selector("gem-select-slot-1", visual);
    let _ = visual.refresh();
    visual.run_until_parked();
    let _ = visual.refresh();

    assert!(
        visual
            .debug_bounds("gem-option-mark-0-Controlled Destruction Support")
            .is_some(),
        "expected Controlled Destruction Support ranked first with mark for Arc"
    );
    assert!(
        visual
            .debug_bounds("gem-option-mark-1-Spell Echo Support")
            .is_some(),
        "expected Spell Echo Support ranked second with mark for Arc"
    );

    // Close the picker, then replace slot 0 with Fireball (same slot (0, 1), new build revision).
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    click_selector("gem-select-slot-0", visual);
    visual.simulate_keystrokes("f i r e enter");
    visual.run_until_parked();

    // Open slot 1 again and paint the very first frame BEFORE background ranking completes.
    press_selector_now("gem-select-slot-1", visual);
    let _ = visual.refresh();
    assert!(
        visual
            .debug_bounds("gem-option-mark-0-Controlled Destruction Support")
            .is_none(),
        "stale DPS mark from previous build revision must not appear before fresh ranking completes"
    );
    assert!(
        visual.debug_bounds("gem-option-name-0-Arc").is_some(),
        "unranked order must start alphabetically while fresh ranking loads"
    );

    // Once fresh ranking completes for Fireball, Wildfire Support (+80%) ranks first.
    visual.run_until_parked();
    let _ = visual.refresh();
    assert!(
        visual
            .debug_bounds("gem-option-mark-0-Wildfire Support")
            .is_some(),
        "expected Wildfire Support ranked first with mark for Fireball"
    );
    assert!(
        visual
            .debug_bounds("gem-option-mark-1-Controlled Destruction Support")
            .is_some(),
        "expected Controlled Destruction Support ranked second with mark for Fireball"
    );
}

#[gpui::test]
fn full_dps_checkbox_forwards_clicked_state_on_disabled_group(cx: &mut TestAppContext) {
    let Some((_fixture, _app, session, visual)) = open_skills_tab("skills_fulldps_disabled", cx)
    else {
        return;
    };

    let gi = add_new_group(&session, visual, Some("a r c enter"));

    // Enable Include in Full DPS, then disable the socket group.
    click_selector("skills-group-fulldps", visual);
    assert_eq!(
        read_group(&session, gi, visual, |g| (g.enabled, g.include_in_full_dps)),
        Some((true, true))
    );

    click_selector("skills-group-enabled", visual);
    assert_eq!(
        read_group(&session, gi, visual, |g| (g.enabled, g.include_in_full_dps)),
        Some((false, true))
    );

    // Clicking the now-unchecked Full DPS checkbox must forward `true`, not clear it to `false`.
    click_selector("skills-group-fulldps", visual);
    assert_eq!(
        read_group(&session, gi, visual, |g| (g.enabled, g.include_in_full_dps)),
        Some((false, true))
    );

    // Re-enabling preserves Include in Full DPS, and clicking it while checked clears it.
    click_selector("skills-group-enabled", visual);
    assert_eq!(
        read_group(&session, gi, visual, |g| (g.enabled, g.include_in_full_dps)),
        Some((true, true))
    );
    click_selector("skills-group-fulldps", visual);
    assert_eq!(
        read_group(&session, gi, visual, |g| (g.enabled, g.include_in_full_dps)),
        Some((true, false))
    );
}

#[gpui::test]
fn skill_diff_shortcut_binds_ctrl_d_and_macos_cmd_d_outside_text_controls(cx: &mut TestAppContext) {
    let Some((_fixture, _app, session, visual)) = open_skills_tab("skills_cmd_d_toggle", cx) else {
        return;
    };

    let gi = add_new_group(&session, visual, Some("a r c enter"));
    click_row(gi, MouseButton::Left, Modifiers::none(), visual);

    let show_diffs = |visual: &VisualTestContext| {
        session.read_with(visual, |s, _| {
            s.build()
                .is_some_and(|b| b.view_state.show_item_stat_differences)
        })
    };
    let initial = show_diffs(visual);

    visual.simulate_keystrokes("ctrl-d");
    visual.run_until_parked();
    assert_eq!(show_diffs(visual), !initial);

    if cfg!(target_os = "macos") {
        visual.simulate_keystrokes("cmd-d");
        visual.run_until_parked();
        assert_eq!(show_diffs(visual), initial);
    }

    // Focusing a text control must block the shortcut from toggling diffs.
    let before_text_focus = show_diffs(visual);
    click_selector("skills-group-label", visual);
    visual.simulate_keystrokes("ctrl-d");
    if cfg!(target_os = "macos") {
        visual.simulate_keystrokes("cmd-d");
    }
    visual.run_until_parked();
    assert_eq!(show_diffs(visual), before_text_focus);
}
