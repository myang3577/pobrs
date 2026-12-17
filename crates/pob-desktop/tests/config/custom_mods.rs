//! The custom modifier groups: live edits, groups, the enable check box, and its stat change.

use gpui::TestAppContext;
use pob_app::ImportTarget;
use pob_desktop::actions::{SelectTab5, SelectTab6};
use pob_fixtures::DesktopFixture;
use pob_workbench::views::config_views::CustomModBlockView;

use super::{CONFIG_XML, Config, open_config};

fn groups(config: &mut Config<'_>) -> Vec<CustomModBlockView> {
    config.store.read_with(config.cx, |store, _| {
        store
            .build()
            .map_or_else(Vec::new, |build| build.custom_mod_blocks.clone())
    })
}

fn group(title: &str, enabled: bool, text: &str) -> CustomModBlockView {
    CustomModBlockView {
        title: title.to_owned(),
        enabled,
        text: text.to_owned(),
    }
}

fn life(config: &mut Config<'_>) -> Option<f64> {
    config.store.read_with(config.cx, |store, _| {
        store
            .build()
            .and_then(|build| build.stats.get("Life").copied())
    })
}

#[gpui::test]
fn edits_apply_live_and_recalculate(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("config_custom_live") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    assert_eq!(groups(&mut config), []);
    let before = life(&mut config);
    config.click("custom-mod-editor-0");
    config.type_text("+50 to maximum Life");
    assert_eq!(
        groups(&mut config),
        [group("Default", true, "+50 to maximum Life")]
    );
    assert!(
        life(&mut config) > before,
        "the build calculates with the group"
    );

    config.click("custom-mod-enable-0");
    assert_eq!(
        groups(&mut config),
        [group("Default", false, "+50 to maximum Life")]
    );
    assert_eq!(life(&mut config), before);
}

#[gpui::test]
fn groups_are_added_renamed_and_deleted(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("config_custom_groups") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.click("custom-mod-editor-0");
    config.type_text("+10 to Strength");
    config.click("custom-mod-add-group");
    assert_eq!(
        groups(&mut config),
        [
            group("Default", true, "+10 to Strength"),
            group("Group 2", true, "")
        ]
    );
    config.click("custom-mod-title-1");
    config.type_text("Core");
    config.click("custom-mod-editor-1");
    config.type_text("+10 to Dexterity");
    config.click("custom-mod-delete-0");
    assert_eq!(
        groups(&mut config),
        [group("Core", true, "+10 to Dexterity")]
    );
    config.click("custom-mod-delete-0");
    assert_eq!(
        groups(&mut config),
        [],
        "the last delete leaves the default group"
    );
    assert!(config.shows("custom-mod-editor-0"));
    assert!(!config.shows("custom-mod-editor-1"));
}

#[gpui::test]
fn the_enable_check_box_shows_the_stat_change_of_a_click(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("config_custom_preview") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.hover("custom-mod-enable-0");
    assert!(
        !config.shows("custom-mod-tooltip"),
        "an empty group has no change"
    );
    config.click("custom-mod-editor-0");
    config.type_text("+50 to maximum Life");
    config.hover("custom-mod-enable-0");
    config.settle();
    assert!(config.shows("custom-mod-tooltip"));
    config.hover("custom-mod-editor-0");
    assert!(!config.shows("custom-mod-tooltip"));
}

#[gpui::test]
fn keyboard_focus_on_the_enable_check_box_shows_its_stat_change(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("config_custom_focus") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.click("custom-mod-editor-0");
    config.type_text("+50 to maximum Life");
    config.hover("config-show-all");
    config.cx.simulate_keystrokes("shift-tab");
    config.settle();
    assert!(config.shows("custom-mod-tooltip"));
    config.cx.simulate_keystrokes("shift-tab");
    config.settle();
    assert!(!config.shows("custom-mod-tooltip"));
}

#[gpui::test]
fn groups_stay_across_tab_switches_and_reset_for_a_new_build(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("config_custom_scope") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.click("custom-mod-editor-0");
    config.type_text("+7 to Strength");
    config.cx.dispatch_action(SelectTab6);
    config.cx.run_until_parked();
    config.cx.dispatch_action(SelectTab5);
    config.cx.run_until_parked();
    assert_eq!(
        groups(&mut config),
        [group("Default", true, "+7 to Strength")]
    );
    config.store.update(config.cx, |store, cx| {
        store.import_build(CONFIG_XML.to_owned(), ImportTarget::New, None, cx);
    });
    config.cx.run_until_parked();
    config.cx.dispatch_action(SelectTab5);
    config.cx.run_until_parked();
    assert_eq!(groups(&mut config), []);
    config.click("custom-mod-add-group");
    assert_eq!(
        groups(&mut config),
        [group("Default", true, ""), group("Group 2", true, "")]
    );
}
