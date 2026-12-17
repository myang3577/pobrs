//! The Mod Browser: search, keyboard selection, add, and cancel.

use gpui::{Modifiers, TestAppContext};
use pob_fixtures::DesktopFixture;

use super::{Config, open_config};

/// The modifier lines of the custom modifier group at `index`.
fn group_text(config: &mut Config<'_>, index: usize) -> Option<String> {
    config.store.read_with(config.cx, |store, _| {
        store
            .build()
            .and_then(|build| build.custom_mod_blocks.get(index).map(|b| b.text.clone()))
    })
}

#[gpui::test]
fn add_mod_opens_the_browser_with_the_focus_in_its_search(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("config_browser_focus") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.click("custom-mod-add-0");
    assert!(config.shows("mod-browser-search"));
    assert!(
        config.shows("mod-browser-row-0"),
        "the browser lists modifiers"
    );
    assert!(!config.shows("mod-browser-clear"));
    config.cx.simulate_input("zzzzz");
    config.cx.run_until_parked();
    assert!(
        !config.shows("mod-browser-row-0"),
        "the search finds nothing"
    );
    assert!(config.shows("mod-browser-clear"));
    config.click("mod-browser-clear");
    assert!(config.shows("mod-browser-row-0"));
    assert!(!config.shows("mod-browser-clear"));
}

#[gpui::test]
fn the_browser_adds_the_selected_line_and_cancel_adds_nothing(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("config_browser_add") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.click("custom-mod-add-0");
    config.hover("mod-browser-row-0");
    assert!(
        config.shows("mod-browser-sources"),
        "a row shows its sources"
    );
    config.hover("mod-browser-help");
    assert!(config.shows("mod-browser-help-tooltip"));
    config.cx.simulate_keystrokes("down");
    config.click("mod-browser-add");
    assert!(
        !config.shows("mod-browser-search"),
        "Add closes the browser"
    );
    let added = group_text(&mut config, 0);
    assert!(added.as_ref().is_some_and(|text| !text.is_empty()));

    config.click("custom-mod-add-0");
    config.click("mod-browser-cancel");
    assert!(!config.shows("mod-browser-search"));
    assert_eq!(group_text(&mut config, 0), added);

    config.click("custom-mod-add-0");
    config.cx.simulate_keystrokes("escape");
    config.cx.run_until_parked();
    assert!(
        !config.shows("mod-browser-search"),
        "Escape closes the browser"
    );
    assert_eq!(group_text(&mut config, 0), added);
}

#[gpui::test]
fn enter_and_a_double_click_add_a_line_on_its_own_line(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("config_browser_enter") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.click("custom-mod-add-0");
    config.cx.simulate_keystrokes("enter");
    config.cx.run_until_parked();
    let first = group_text(&mut config, 0).unwrap_or_default();
    assert_ne!(first, "");
    assert!(!first.contains('\n'));

    config.click("custom-mod-add-0");
    let row = config.bounds("mod-browser-row-0");
    assert!(row.is_some());
    if let Some(row) = row {
        config.cx.simulate_click(row.center(), Modifiers::default());
        config.cx.simulate_event(gpui::MouseDownEvent {
            button: gpui::MouseButton::Left,
            position: row.center(),
            modifiers: Modifiers::default(),
            click_count: 2,
            first_mouse: false,
        });
        config.cx.simulate_event(gpui::MouseUpEvent {
            button: gpui::MouseButton::Left,
            position: row.center(),
            modifiers: Modifiers::default(),
            click_count: 2,
        });
        config.cx.run_until_parked();
    }
    assert!(
        !config.shows("mod-browser-search"),
        "a double click adds and closes"
    );
    assert_eq!(
        group_text(&mut config, 0),
        Some(format!("{first}\n{first}"))
    );
}

#[gpui::test]
fn the_selected_row_has_an_outline(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("config_browser_outline") else {
        return;
    };
    let mut config = open_config(&fixture, cx);
    config.click("custom-mod-add-0");
    let outline = config.bounds("list-selected-outline");
    let row = config.bounds("mod-browser-row-0");
    assert!(
        outline
            .zip(row)
            .is_some_and(|(outline, row)| outline.contains(&row.center())),
        "the outline frames the first row, which the browser selects"
    );
}
