//! The gem field: its list, its keys, and its tooltips.

use std::time::Duration;

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use pob_desktop::SessionController;

use super::fixture::{click_selector, press_selector_now};
use super::{open_skills_tab, shows};

/// Whether the open list shows a row for the gem `name`.
fn lists(name: &str, visual: &mut VisualTestContext) -> bool {
    let _ = visual.refresh();
    (0..8).any(|index| {
        let selector: &'static str =
            Box::leak(format!("gem-option-name-{index}-{name}").into_boxed_str());
        visual.debug_bounds(selector).is_some()
    })
}

/// The names of the gems of the first group.
fn gems(session: &Entity<SessionController>, visual: &VisualTestContext) -> Vec<String> {
    session.read_with(visual, |session, _| {
        let group = session.build().and_then(|build| build.skills.first());
        group.map_or_default(|group| group.gems.iter().map(|g| g.name_spec.clone()).collect())
    })
}

#[gpui::test]
fn the_list_has_the_gems_that_fit_the_slot(cx: &mut TestAppContext) {
    let Some((_fixture, _, session, visual)) = open_skills_tab("skills_gem_list_scope", cx) else {
        return;
    };
    // The first gem of a group is a skill, but a search also finds supports.
    click_selector("skills-new-btn", visual);
    let _ = visual.refresh();
    visual.run_until_parked();
    assert!(lists("Arc", visual) && lists("Fireball", visual));
    assert!(!lists("Spell Echo Support", visual));
    visual.simulate_keystrokes("e c h o");
    assert!(lists("Spell Echo Support", visual));
    visual.simulate_keystrokes("secondary-a backspace a r c enter");
    visual.run_until_parked();
    assert_eq!(gems(&session, visual), ["Arc"]);

    // A skill gem has a list of skills, with the check mark on the chosen gem.
    click_selector("gem-select-slot-0", visual);
    assert!(shows("gem-option-chosen-0-Arc", visual));
    assert!(!lists("Spell Echo Support", visual));
    visual.simulate_keystrokes("e c h o");
    assert!(!lists("Spell Echo Support", visual));
    visual.simulate_keystrokes("escape");

    // The next slot has a list of supports, but a search also finds skills.
    click_selector("gem-select-slot-1", visual);
    assert!(lists("Spell Echo Support", visual) && !lists("Fireball", visual));
    visual.simulate_keystrokes("f i r e b");
    assert!(lists("Fireball", visual));
}

#[gpui::test]
fn the_keys_open_the_list_move_in_it_and_close_it(cx: &mut TestAppContext) {
    let Some((_fixture, _, session, visual)) = open_skills_tab("skills_gem_list_keys", cx) else {
        return;
    };
    click_selector("skills-new-btn", visual);
    let _ = visual.refresh();
    visual.run_until_parked();
    visual.simulate_keystrokes("a r c enter");
    visual.run_until_parked();

    // Enter closes the list and leaves the focus on the field, where Down opens the list again.
    assert!(!shows("gem-list", visual));
    visual.simulate_keystrokes("down");
    assert!(shows("gem-list", visual));
    visual.simulate_keystrokes("escape");
    assert!(!shows("gem-list", visual));
    assert_eq!(gems(&session, visual), ["Arc"], "Escape keeps the gem");

    // The highlight starts on the chosen skill.
    visual.simulate_keystrokes("enter");
    assert!(shows("gem-list", visual));
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    assert_eq!(gems(&session, visual), ["Fireball"]);

    // A search without a result keeps the list and the gem.
    visual.simulate_keystrokes("enter x x x enter");
    assert!(shows("gem-list", visual));
    assert_eq!(gems(&session, visual), ["Fireball"]);

    // A click outside closes the list, and a click on a row picks its gem.
    click_selector("skills-group-enabled", visual);
    assert!(!shows("gem-list", visual));
    click_selector("gem-select-slot-1", visual);
    click_selector("gem-option-name-1-Controlled Destruction Support", visual);
    assert_eq!(
        gems(&session, visual),
        ["Fireball", "Controlled Destruction Support"]
    );
}

#[gpui::test]
fn a_gem_shows_its_card_and_the_search_field_shows_the_search_syntax(cx: &mut TestAppContext) {
    let Some((_fixture, _, _, visual)) = open_skills_tab("skills_empty_gem_tooltip", cx) else {
        return;
    };
    click_selector("skills-new-btn", visual);
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();

    let gem_box = visual.debug_bounds("gem-select-slot-0");
    assert!(gem_box.is_some(), "the empty gem slot shows");
    let center = gem_box.unwrap_or_default().center();
    visual.simulate_mouse_move(center, None, Modifiers::default());
    visual.executor().advance_clock(Duration::from_secs(1));
    visual.run_until_parked();

    assert!(
        visual.debug_bounds("gem-closed-tooltip").is_none(),
        "an empty slot has no gem card"
    );

    click_selector("gem-select-slot-0", visual);
    let _ = visual.refresh();
    let list = visual.debug_bounds("gem-list").unwrap_or_default();
    let search = point(list.center().x, list.top() + px(24.));
    visual.simulate_mouse_move(search, None, Modifiers::default());
    visual.executor().advance_clock(Duration::from_secs(1));
    visual.run_until_parked();
    let syntax_tooltip: &'static str =
        Box::leak(format!("tooltip-{}", pob_format::search::SYNTAX_HELP).into_boxed_str());
    assert!(
        visual.debug_bounds(syntax_tooltip).is_some(),
        "the search field shows the shared search syntax tooltip"
    );

    visual.simulate_keystrokes("a r c enter");
    visual.run_until_parked();
    visual.simulate_mouse_move(center, None, Modifiers::default());
    visual.run_until_parked();
    assert!(
        visual.debug_bounds("gem-closed-tooltip").is_some(),
        "hovering a filled gem slot still renders its gem tooltip card"
    );
}

#[gpui::test]
fn enter_picks_only_a_highlighted_row(cx: &mut TestAppContext) {
    let Some((_fixture, _, session, visual)) = open_skills_tab("skills_enter_highlight", cx) else {
        return;
    };

    // An empty skill slot has no highlighted row, so Enter keeps the list open and adds nothing.
    click_selector("skills-new-btn", visual);
    let _ = visual.refresh();
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(shows("gem-list", visual));
    assert_eq!(gems(&session, visual), Vec::<String>::new());

    // Add Arc, then test the empty support slot before and after ranking arrives.
    visual.simulate_keystrokes("a r c enter");
    visual.run_until_parked();
    assert_eq!(gems(&session, visual), ["Arc"]);

    // Before ranking finishes, no row is highlighted in an empty support slot, so Enter does
    // nothing.
    press_selector_now("gem-select-slot-1", visual);
    let _ = visual.refresh();
    assert!(visual.debug_bounds("gem-list").is_some());
    assert!(
        visual
            .debug_bounds("gem-list-stat-Calculating...")
            .is_some(),
        "ranking must still be running when Enter is pressed"
    );
    visual.simulate_keystrokes("enter");
    let _ = visual.refresh();
    assert!(
        visual.debug_bounds("gem-list").is_some(),
        "Enter must not pick an unhighlighted row while ranking runs"
    );
    assert_eq!(gems(&session, visual), ["Arc"]);

    // Once ranking finishes, row 0 (Controlled Destruction Support, +50%) is highlighted and Enter
    // picks it.
    visual.run_until_parked();
    let _ = visual.refresh();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(!shows("gem-list", visual));
    assert_eq!(
        gems(&session, visual),
        ["Arc", "Controlled Destruction Support"]
    );

    // Replace with Spell Echo Support (ranked second behind Controlled Destruction Support).
    click_selector("gem-select-slot-1", visual);
    visual.simulate_keystrokes("s p e l l enter");
    visual.run_until_parked();
    assert_eq!(gems(&session, visual), ["Arc", "Spell Echo Support"]);

    // Filled support slot before ranking finishes: current gem is highlighted, so Enter keeps it.
    press_selector_now("gem-select-slot-1", visual);
    let _ = visual.refresh();
    assert!(
        visual
            .debug_bounds("gem-list-stat-Calculating...")
            .is_some(),
        "ranking must still be running when Enter is pressed on a filled support slot"
    );
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(!shows("gem-list", visual));
    assert_eq!(gems(&session, visual), ["Arc", "Spell Echo Support"]);

    // Filled support slot after ranking finishes: Enter (twice from the focused field) keeps it.
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(shows("gem-list", visual));
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(!shows("gem-list", visual));
    assert_eq!(gems(&session, visual), ["Arc", "Spell Echo Support"]);

    // Moving up from the highlighted Spell Echo Support (row 1) picks row 0 (Controlled
    // Destruction).
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    visual.simulate_keystrokes("up enter");
    visual.run_until_parked();
    assert_eq!(
        gems(&session, visual),
        ["Arc", "Controlled Destruction Support"]
    );
}
