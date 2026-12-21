//! The quick switcher (Mod+K): it lists every user action where it has a handler and the tabs of
//! the build, and runs the selected row where the focus was.

use gpui::{Entity, Focusable, MenuItem, TestAppContext, VisualTestContext};
use pob_desktop::DesktopApp;
use pob_desktop::dialogs::quick_switcher::{ActionListing, HIDDEN_ACTIONS, action_listing};
use pob_desktop::tabs::TabId;
use pob_desktop::windows::menus::menus;

use super::{open_shell, write_both_games};
use crate::support::app::new_fixture;

/// The titles of the rows that the open switcher shows.
fn shown_titles(app: &Entity<DesktopApp>, visual: &mut VisualTestContext) -> Vec<String> {
    visual.update(|_, cx| {
        app.read(cx)
            .quick_switcher()
            .into_iter()
            .flat_map(|switcher| switcher.read(cx).shown_titles())
            .map(|title| title.to_string())
            .collect()
    })
}

/// Opens the switcher with Mod+K, types `text`, and presses Enter.
fn run(text: &str, visual: &mut VisualTestContext) {
    visual.simulate_keystrokes("secondary-k");
    visual.run_until_parked();
    visual.simulate_input(text);
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
}

/// A new action namespace must choose whether its actions are commands, and each hidden action
/// must exist, so that the lists stay true as actions come and go.
#[gpui::test]
fn every_action_is_shown_or_hidden(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("switcher_actions") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_app, _session, visual) = open_shell(&fixture, data_dir, cx);
    visual.update(|_, cx| {
        let names = cx.all_action_names();
        for name in names {
            let listing = action_listing(name);
            assert!(listing.is_some(), "{name} is in no switcher namespace list");
            if listing == Some(ActionListing::Shown) {
                assert!(
                    cx.action_documentation().contains_key(name),
                    "{name} has a doc comment for its command row"
                );
            }
        }
        for hidden in HIDDEN_ACTIONS {
            assert!(names.contains(hidden), "{hidden} is an action");
        }
    });
}

/// Each menu item is also a command, except the text edits of the Edit menu.
#[gpui::test]
fn the_menu_actions_are_commands(cx: &mut TestAppContext) {
    let mut items: Vec<MenuItem> =
        cx.update(|cx| menus(cx).into_iter().flat_map(|menu| menu.items).collect());
    while let Some(item) = items.pop() {
        match item {
            MenuItem::Action { action, .. } => {
                let name = action.name();
                if !name.starts_with("text_control::") {
                    assert_eq!(action_listing(name), Some(ActionListing::Shown), "{name}");
                }
            }
            MenuItem::Submenu(menu) => items.extend(menu.items),
            MenuItem::Separator | MenuItem::SystemMenu(_) => {}
        }
    }
}

#[gpui::test]
fn mod_k_goes_to_a_tab_and_runs_a_command(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("switcher_run") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _session, visual) = open_shell(&fixture, data_dir, cx);
    app.update(visual, |app, cx| app.select_tab(TabId::Tree, cx));
    visual.run_until_parked();

    visual.simulate_keystrokes("secondary-k");
    visual.run_until_parked();
    assert!(app.read_with(visual, |app, _| app.is_quick_switcher_open()));
    let titles = shown_titles(&app, visual);
    assert!(titles.iter().any(|title| title == "Save As"), "{titles:?}");
    assert!(titles.iter().any(|title| title == "Calcs"), "{titles:?}");
    assert!(!titles.iter().any(|title| title == "Dismiss Popover"));
    let save_keys = visual.update(|_, cx| {
        app.read(cx)
            .quick_switcher()
            .and_then(|switcher| switcher.read(cx).shown_row("Save"))
            .and_then(|row| row.keys)
    });
    assert!(save_keys.is_some(), "the Save row shows its key");
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(!app.read_with(visual, |app, _| app.is_quick_switcher_open()));

    run("is:tab calcs", visual);
    assert!(!app.read_with(visual, |app, _| app.is_quick_switcher_open()));
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tab()),
        Some(TabId::Calcs)
    );

    // "save" ranks Save first; Down selects Save As.
    visual.simulate_keystrokes("secondary-k");
    visual.run_until_parked();
    visual.simulate_input("save");
    visual.run_until_parked();
    assert_eq!(shown_titles(&app, visual)[..2], ["Save", "Save As"]);
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    assert!(app.read_with(visual, |app, _| app.is_save_as_open()));
}

#[gpui::test]
fn escape_returns_the_focus_and_mod_k_closes(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("switcher_focus") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _session, visual) = open_shell(&fixture, data_dir, cx);
    let root_focused = |visual: &mut VisualTestContext| {
        visual.update(|window, cx| app.read(cx).focus_handle(cx).is_focused(window))
    };
    assert!(root_focused(visual));

    visual.simulate_keystrokes("secondary-k");
    visual.run_until_parked();
    assert!(!root_focused(visual), "the search has the focus");
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(root_focused(visual));

    visual.simulate_keystrokes("secondary-k");
    visual.run_until_parked();
    visual.simulate_keystrokes("secondary-k");
    visual.run_until_parked();
    assert!(!app.read_with(visual, |app, _| app.is_quick_switcher_open()));
    assert!(root_focused(visual));
}
