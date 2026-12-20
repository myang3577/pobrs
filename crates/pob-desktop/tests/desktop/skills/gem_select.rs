//! The gem box: kind filters and closed-slot tooltips.

use std::time::Duration;

use gpui::{Modifiers, TestAppContext, VisualTestContext};

use super::fixture::click_selector;
use super::open_skills_tab;

/// Whether the open list shows a row for the gem `name`.
fn lists(name: &str, visual: &mut VisualTestContext) -> bool {
    let _ = visual.refresh();
    (0..8).any(|index| {
        let selector: &'static str =
            Box::leak(format!("gem-option-name-{index}-{name}").into_boxed_str());
        visual.debug_bounds(selector).is_some()
    })
}

#[gpui::test]
fn a_click_on_the_open_gem_box_shows_all_gem_kinds(cx: &mut TestAppContext) {
    let Some((_fixture, _, _, visual)) = open_skills_tab("skills_gem_kind_reset", cx) else {
        return;
    };
    click_selector("skills-new-btn", visual);
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();

    let gem_box = visual.debug_bounds("gem-select-slot-0");
    assert!(gem_box.is_some(), "the gem box shows");
    let center = gem_box.unwrap_or_default().center();
    visual.simulate_mouse_move(center, None, Modifiers::default());
    visual.run_until_parked();
    click_selector("gem-kind-S-slot-0", visual);
    assert!(lists("Spell Echo Support", visual));
    assert!(!lists("Arc", visual), "S shows only supports");

    click_selector("gem-select-slot-0", visual);
    assert!(
        lists("Arc", visual),
        "the click shows the active gems again"
    );
    assert!(lists("Spell Echo Support", visual));
}

#[gpui::test]
fn an_empty_gem_slot_shows_only_the_shared_search_syntax_tooltip(cx: &mut TestAppContext) {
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

    let syntax_tooltip: &'static str =
        Box::leak(format!("tooltip-{}", pob_format::search::SYNTAX_HELP).into_boxed_str());
    assert!(
        visual.debug_bounds(syntax_tooltip).is_some(),
        "hovering an empty gem slot shows the shared search syntax tooltip"
    );
    assert!(
        visual.debug_bounds("gem-closed-tooltip").is_none(),
        "hovering an empty gem slot does not render a second closed tooltip"
    );

    click_selector("gem-select-slot-0", visual);
    visual.simulate_keystrokes("a r c enter");
    visual.run_until_parked();
    visual.simulate_mouse_move(center, None, Modifiers::default());
    visual.run_until_parked();
    assert!(
        visual.debug_bounds("gem-closed-tooltip").is_some(),
        "hovering a filled gem slot still renders its gem tooltip card"
    );
}
