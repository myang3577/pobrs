//! The options of the catalog: check boxes, number fields, lists, the search, Show All, and the
//! sections that collapse.

use gpui::{Focusable, TestAppContext};
use pob_desktop::actions::{SelectTab5, SelectTab6};

use super::open_config;
use crate::support::app::new_fixture;
use crate::support::keys::press;

#[gpui::test]
fn saves_a_check_box_and_restores_the_default(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("config_check") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    assert_eq!(config.saved("conditionFullLife"), None);
    config.click("config-check-conditionFullLife");
    assert_eq!(config.saved("conditionFullLife").as_deref(), Some("true"));
    config.click("config-check-conditionFullLife");
    assert_eq!(config.saved("conditionFullLife"), None);
}

#[gpui::test]
fn saves_and_clears_a_number(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("config_number") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.click("config-control-conditionStationary");
    config.type_text("30");
    config.cx.simulate_keystrokes("enter");
    config.cx.run_until_parked();
    assert_eq!(config.saved("conditionStationary").as_deref(), Some("30"));
    config.type_text("");
    config.cx.simulate_keystrokes("enter");
    config.cx.run_until_parked();
    assert_eq!(config.saved("conditionStationary"), None);
}

#[gpui::test]
fn saves_a_list_choice_and_restores_the_default(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("config_list") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.click("config-control-resourceGainMode");
    config.cx.simulate_keystrokes("down enter");
    config.cx.run_until_parked();
    assert_eq!(config.saved("resourceGainMode").as_deref(), Some("MAX"));
    config.click("config-control-resourceGainMode");
    config.cx.simulate_keystrokes("up enter");
    config.cx.run_until_parked();
    assert_eq!(config.saved("resourceGainMode"), None);
}

#[gpui::test]
fn the_search_finds_options_by_label_and_keeps_the_custom_modifiers(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("config_search") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    assert!(!config.shows("config-search-clear"));
    config.search("STATIONARY|lowlife");
    assert!(config.shows("config-option-conditionStationary"));
    assert!(config.shows("config-option-conditionLowLife"));
    assert!(!config.shows("config-option-conditionFullLife"));
    assert!(config.shows("custom-mod-add-group"));
    config.click("config-search-clear");
    assert!(config.shows("config-option-conditionFullLife"));
    assert!(!config.shows("config-search-clear"));
    let search = config
        .tab()
        .read_with(config.cx, |tab, _| tab.search().clone());
    assert_eq!(search.read_with(config.cx, |s, _| s.text().to_string()), "");
}

#[gpui::test]
fn ctrl_f_focuses_the_search_also_from_a_text_field(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("config_ctrl_f") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    let search = config
        .tab()
        .read_with(config.cx, |tab, _| tab.search().clone());
    let search_focused = |config: &mut super::Config<'_>| {
        config
            .cx
            .update(|window, cx| search.read(cx).focus_handle(cx).is_focused(window))
    };
    config.cx.simulate_keystrokes("secondary-f");
    assert!(search_focused(&mut config));

    for field in ["config-control-conditionStationary", "custom-mod-editor-0"] {
        config.click(field);
        assert!(!search_focused(&mut config), "{field} has the focus");
        config.cx.simulate_keystrokes("secondary-f");
        assert!(search_focused(&mut config), "secondary-f from {field}");
    }
}

#[gpui::test]
fn show_all_switches_its_label(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("config_show_all") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    let label = |config: &mut super::Config<'_>| {
        config.tab().read_with(config.cx, |tab, _| tab.shows_all())
    };
    assert!(!label(&mut config));
    config.click("config-show-all");
    assert!(label(&mut config));
    config.click("config-show-all");
    assert!(!label(&mut config));
}

#[gpui::test]
fn a_search_opens_a_collapsed_section_until_it_ends(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("config_collapse") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.click("config-section-Options");
    assert!(!config.shows("config-option-conditionFullLife"));
    config.search("full");
    assert!(config.shows("config-option-conditionFullLife"));
    config.search("");
    assert!(!config.shows("config-option-conditionFullLife"));
}

#[gpui::test]
fn escape_empties_the_search(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("config_search_escape") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.search("stationary");
    assert!(!config.shows("config-option-conditionFullLife"));
    config.cx.simulate_keystrokes("escape");
    assert!(config.shows("config-option-conditionFullLife"));
    assert!(!config.shows("config-search-clear"));
}

#[gpui::test]
fn enter_and_space_toggle_the_focused_section(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("config_collapse_keys") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.click("config-section-Options");
    assert!(!config.shows("config-option-conditionFullLife"));
    press(config.cx, "enter");
    assert!(config.shows("config-option-conditionFullLife"));
    press(config.cx, "space");
    assert!(!config.shows("config-option-conditionFullLife"));
}

#[gpui::test]
fn a_toggle_during_a_search_stays_for_when_the_search_ends(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("config_collapse_search") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.search("full");
    config.click("config-section-Options");
    assert!(
        config.shows("config-option-conditionFullLife"),
        "a search keeps it open"
    );
    config.search("");
    assert!(!config.shows("config-option-conditionFullLife"));
    config.search("full");
    config.click("config-section-Options");
    config.search("");
    assert!(config.shows("config-option-conditionFullLife"));
}

#[gpui::test]
fn ctrl_d_hides_the_stat_changes_and_the_build_keeps_it(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("config_ctrl_d") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    let shown = |config: &mut super::Config<'_>| {
        config.session.read_with(config.cx, |session, _| {
            session
                .build()
                .is_some_and(|build| build.view_state.show_item_stat_differences)
        })
    };
    assert!(shown(&mut config));
    assert!(!config.shows("diffs-hidden-chip"));
    config.cx.simulate_keystrokes("secondary-d");
    config.cx.run_until_parked();
    assert!(!shown(&mut config));
    assert!(config.shows("diffs-hidden-chip"));
    config.click("diffs-hidden-chip");
    assert!(shown(&mut config));
}

#[gpui::test]
fn another_tab_resets_the_search_show_all_and_collapsed_sections(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("config_leave") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.click("config-show-all");
    config.click("config-section-Options");
    config.search("full");
    config.cx.dispatch_action(SelectTab6);
    config.cx.run_until_parked();
    config.cx.dispatch_action(SelectTab5);
    config.cx.run_until_parked();
    assert!(!config.shows("config-search-clear"));
    assert!(config.shows("config-option-conditionStationary"));
    assert!(!config.tab().read_with(config.cx, |tab, _| tab.shows_all()));
}

#[gpui::test]
fn keyboard_focus_in_a_row_shows_its_tooltip(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("config_focus_tooltip") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.click("custom-mod-editor-0");
    config.type_text("+50 to maximum Life while on Full Life");
    config.click("config-check-conditionFullLife");
    config.hover("config-show-all");
    config.settle();
    assert!(!config.shows("config-option-tooltip"));

    config.cx.simulate_keystrokes("shift-tab tab");
    config.settle();
    assert!(
        config.shows("config-option-tooltip"),
        "the focused check box shows its stat change"
    );
    config.cx.simulate_keystrokes("tab");
    config.settle();
    assert!(!config.shows("config-option-tooltip"));
}
