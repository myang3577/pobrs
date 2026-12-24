//! The panel of the selected socket group: the damage that each support adds, the best supports,
//! the main skill, and the commands of the page.

use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext};

use super::fixture::{click_row, click_selector};
use super::{main_group, open_skills_tab};

/// Adds a group with `gems` through the page. Each entry is the keys that find the gem.
fn add_group(gems: &[&str], visual: &mut VisualTestContext) {
    click_selector("skills-new-btn", visual);
    let _ = visual.refresh();
    visual.run_until_parked();
    for (index, keys) in gems.iter().enumerate() {
        if index > 0 {
            let selector = ["", "gem-select-slot-1", "gem-select-slot-2"][index];
            click_selector(selector, visual);
        }
        visual.simulate_keystrokes(keys);
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
    }
    let _ = visual.refresh();
}

fn shows(selector: &'static str, visual: &mut VisualTestContext) -> bool {
    let _ = visual.refresh();
    visual.run_until_parked();
    let _ = visual.refresh();
    visual.debug_bounds(selector).is_some()
}

fn run_command(name: &str, visual: &mut VisualTestContext) {
    let built = visual.update(|window, cx| {
        cx.build_action(name, None)
            .map(|action| window.dispatch_action(action, cx))
            .is_ok()
    });
    assert!(built, "{name} is an action");
    visual.run_until_parked();
    let _ = visual.refresh();
}

#[gpui::test]
fn each_support_shows_the_damage_that_it_adds_to_its_group(cx: &mut TestAppContext) {
    let Some((_fixture, _app, session, visual)) = open_skills_tab("skills_support_gain", cx) else {
        return;
    };
    add_group(&["f i r e b", "c o n t r o l", "w i l d f"], visual);
    assert!(shows("skills-gem-gain-1-+50.0%", visual));
    assert!(shows("skills-gem-gain-2-+80.0%", visual));

    // The second group is not the main skill, and its supports show the gain of its own skill.
    add_group(&["a r c", "c o n t r o l", "w i l d f"], visual);
    assert_eq!(main_group(&session, visual), Some(1));
    assert!(shows("skills-gem-gain-1-+50.0%", visual));
    assert!(shows("skills-gem-gain-2-Cannot support", visual));

    // A disabled support shows what it would add.
    click_selector("skills-gem-enabled-1", visual);
    assert!(shows("skills-gem-gain-1-+50.0%", visual));
}

#[gpui::test]
fn the_best_support_button_lists_supports_by_gain_for_the_main_skill(cx: &mut TestAppContext) {
    let Some((_fixture, _app, session, visual)) = open_skills_tab("skills_best_support", cx) else {
        return;
    };
    session.update(visual, |session, cx| {
        let mut options = session.build().map_or_default(|build| build.gem_options);
        options.sort_gems_by_dps = false;
        session.set_gem_options(options, cx);
    });
    visual.run_until_parked();
    add_group(&["f i r e b"], visual);
    click_selector("skills-best-support", visual);
    assert!(shows("gem-option-name-0-Wildfire Support", visual));
    assert!(shows(
        "gem-option-name-1-Controlled Destruction Support",
        visual
    ));
    assert!(shows("gem-option-name-2-Spell Echo Support", visual));
    assert!(!shows("gem-option-name-3-Arc", visual));
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(shows("skills-gem-gain-1-+80.0%", visual));

    // The ranking compares the main skill, so the button is off for another group.
    add_group(&["a r c"], visual);
    click_selector("skills-best-support", visual);
    assert!(!shows("gem-option-row-0", visual));
}

#[gpui::test]
fn the_button_sets_the_main_skill(cx: &mut TestAppContext) {
    let Some((_fixture, _app, session, visual)) = open_skills_tab("skills_set_main", cx) else {
        return;
    };
    add_group(&["f i r e b"], visual);
    add_group(&["a r c"], visual);
    assert_eq!(main_group(&session, visual), Some(1));
    click_selector("skills-set-main", visual);
    assert_eq!(main_group(&session, visual), Some(2));
    assert!(shows("skills-main-mark", visual));
    assert!(!shows("skills-set-main", visual));

    click_row(0, MouseButton::Left, Modifiers::none(), visual);
    run_command("skills::SetMainSkill", visual);
    assert_eq!(main_group(&session, visual), Some(1));
}

#[gpui::test]
fn an_empty_build_explains_the_page_and_the_commands_work(cx: &mut TestAppContext) {
    let Some((_fixture, _app, session, visual)) = open_skills_tab("skills_empty_page", cx) else {
        return;
    };
    assert!(shows("skills-empty", visual));
    run_command("skills::NewSocketGroup", visual);
    let groups = session.read_with(visual, |s, _| s.build().map_or(0, |b| b.skills.len()));
    assert_eq!(groups, 1);
    assert!(!shows("skills-empty", visual));

    assert!(!shows("skills-default-quality", visual));
    // The list of the first gem is open and covers the button.
    visual.simulate_keystrokes("escape");
    click_selector("skills-gem-options", visual);
    assert!(shows("skills-default-quality", visual));
    run_command("skills::ToggleGemOptions", visual);
    assert!(!shows("skills-default-quality", visual));
}
