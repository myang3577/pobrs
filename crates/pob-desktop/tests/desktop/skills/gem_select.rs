//! The gem box: a click on the open box ends the `A` or `S` filter and keeps the list open.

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
