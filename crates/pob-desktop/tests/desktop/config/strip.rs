//! The chips of the changed options: they reset an option, and they go to it.

use gpui::TestAppContext;

use super::open_config;
use crate::support::app::new_fixture;

#[gpui::test]
fn a_changed_option_has_a_chip_that_resets_it(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("config_chip_reset") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    assert!(!config.shows("config-chip-conditionFullLife"));
    config.click("config-check-conditionFullLife");
    assert!(config.shows("config-chip-conditionFullLife"));
    assert!(!config.shows("config-chip-conditionLowLife"));
    config.click("config-chip-reset-conditionFullLife");
    assert_eq!(config.saved("conditionFullLife"), None);
    assert!(!config.shows("config-chip-conditionFullLife"));
}

#[gpui::test]
fn a_reset_of_a_tile_and_its_count_is_one_undo_step(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("config_chip_count") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.click("config-check-usePowerCharges");
    config.click("config-control-overridePowerCharges");
    config.type_text("2");
    config.cx.simulate_keystrokes("enter");
    config.cx.run_until_parked();
    let values = |config: &mut super::Config<'_>| {
        ["usePowerCharges", "overridePowerCharges"].map(|name| config.saved(name))
    };
    let set = [Some("true".to_owned()), Some("2".to_owned())];
    assert_eq!(
        values(&mut config),
        set,
        "the field does not turn the tile off"
    );
    assert!(
        !config.shows("config-chip-overridePowerCharges"),
        "a tile and its count have one chip"
    );

    config.click("config-chip-reset-usePowerCharges");
    assert_eq!(values(&mut config), [None, None]);
    config
        .session
        .update(config.cx, pob_desktop::SessionController::undo);
    config.cx.run_until_parked();
    assert_eq!(values(&mut config), set);
}

#[gpui::test]
fn a_chip_goes_to_an_option_that_the_search_or_a_closed_group_hides(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("config_chip_reveal") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.click("config-check-conditionFullLife");
    config.click("config-section-You are");
    config.search("stationary");
    assert!(!config.shows("config-option-conditionFullLife"));
    config.click("config-chip-conditionFullLife");
    assert!(config.shows("config-option-conditionFullLife"));
    assert!(!config.shows("config-search-clear"), "the search ends");
    assert_eq!(config.saved("conditionFullLife").as_deref(), Some("true"));
}

#[gpui::test]
fn a_chip_scrolls_its_option_into_view(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("config_chip_scroll") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.click("config-check-conditionLowLife");
    config
        .cx
        .simulate_resize(gpui::size(gpui::px(1000.), gpui::px(420.)));
    config.cx.run_until_parked();
    let height = gpui::px(420.);
    let place = |config: &mut super::Config<'_>| {
        config
            .bounds("config-option-conditionLowLife")
            .map(|bounds| bounds.bottom())
    };
    assert!(place(&mut config).is_some_and(|bottom| bottom > height));
    config.click("config-chip-conditionLowLife");
    assert!(place(&mut config).is_some_and(|bottom| bottom < height));
}
