//! The quick switcher (Mod+K): it lists every user action where it has a handler, the game switch,
//! and the tabs of the build, and runs the selected row where the focus was.

use gpui::{Action, Entity, Focusable, MenuItem, Modifiers, TestAppContext, VisualTestContext};
use pob_core::Game;
use pob_desktop::DesktopApp;
use pob_desktop::actions::SelectPage;
use pob_desktop::dialogs::quick_switcher::{
    ActionListing, HIDDEN_ACTIONS, SwitcherGroup, action_listing,
};
use pob_desktop::tabs::TabId;
use pob_desktop::windows::menus::menus;
use pob_fixtures::DesktopFixture;

use super::{open_shell, run_switcher, write_both_games};
use crate::support::app::new_fixture;
use crate::support::keys::press;

/// The shell of a new fixture `name`, with the game data of both games.
fn open_switcher_shell<'a>(
    name: &str,
    cx: &'a mut TestAppContext,
) -> Option<(
    DesktopFixture,
    Entity<DesktopApp>,
    &'a mut VisualTestContext,
)> {
    let fixture = new_fixture(name)?;
    let data_dir = write_both_games(&fixture);
    let (app, _session, visual) = open_shell(&fixture, data_dir, cx);
    Some((fixture, app, visual))
}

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

/// A new action namespace must choose whether its actions are commands, and each hidden action
/// must exist, so that the lists stay true as actions come and go.
#[gpui::test]
fn every_action_is_shown_or_hidden(cx: &mut TestAppContext) {
    let Some((_fixture, _app, visual)) = open_switcher_shell("switcher_actions", cx) else {
        return;
    };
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

/// Each menu item is also a command, except the text edits of the Edit menu and the pages, which
/// have their own rows.
#[gpui::test]
fn the_menu_actions_are_commands(cx: &mut TestAppContext) {
    let mut items: Vec<MenuItem> =
        cx.update(|cx| menus(cx).into_iter().flat_map(|menu| menu.items).collect());
    while let Some(item) = items.pop() {
        match item {
            MenuItem::Action { action, .. } => {
                let name = action.name();
                let is_page = name == Action::name(&SelectPage(0));
                if !is_page && !name.starts_with("text_control::") {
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
    let Some((_fixture, app, visual)) = open_switcher_shell("switcher_run", cx) else {
        return;
    };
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

    run_switcher("is:page calcs", "enter", visual);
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
    let Some((_fixture, app, visual)) = open_switcher_shell("switcher_focus", cx) else {
        return;
    };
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

    press(visual, "secondary-k");
    press(visual, "secondary-k");
    assert!(!app.read_with(visual, |app, _| app.is_quick_switcher_open()));
    assert!(root_focused(visual));
}

/// The keys of a row are those of the focus: the tree canvas binds its own zoom keys.
#[gpui::test]
fn the_rows_follow_the_focus_with_its_keys(cx: &mut TestAppContext) {
    let Some((_fixture, app, visual)) = open_switcher_shell("switcher_context", cx) else {
        return;
    };
    app.update(visual, |app, cx| app.select_tab(TabId::Tree, cx));
    visual.run_until_parked();
    let canvas = visual.update(|_, cx| app.read(cx).tree_tab().read(cx).focus_handle(cx));
    visual.update(|window, cx| window.focus(&canvas, cx));
    visual.run_until_parked();

    visual.simulate_keystrokes("secondary-k");
    visual.run_until_parked();
    let zoom_keys = visual.update(|_, cx| {
        app.read(cx)
            .quick_switcher()
            .and_then(|switcher| switcher.read(cx).shown_row("Reset View"))
            .and_then(|row| row.keys)
    });
    assert_eq!(zoom_keys.as_deref(), Some("0"));
}

/// Tab and a click on a row keep the focus in the search, so Escape closes the switcher.
#[gpui::test]
fn the_search_keeps_the_focus(cx: &mut TestAppContext) {
    let Some((_fixture, app, visual)) = open_switcher_shell("switcher_trap", cx) else {
        return;
    };
    let open = |visual: &mut VisualTestContext| {
        visual.update(|_, cx| app.read(cx).is_quick_switcher_open())
    };

    visual.simulate_keystrokes("secondary-k");
    visual.run_until_parked();
    visual.simulate_keystrokes("tab tab shift-tab");
    visual.run_until_parked();
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(!open(visual), "Escape closes after Tab");

    visual.simulate_keystrokes("secondary-k");
    visual.run_until_parked();
    let row = visual.debug_bounds("quick-switcher-row-1");
    assert!(row.is_some(), "the first row under the header shows");
    if let Some(row) = row {
        visual.simulate_click(row.center(), Modifiers::none());
        visual.run_until_parked();
    }
    assert!(open(visual), "one click selects a row");
    visual.simulate_input("calcs");
    visual.run_until_parked();
    assert_eq!(shown_titles(&app, visual), ["Calcs"]);
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(!open(visual), "Escape closes after a click");
}

#[gpui::test]
fn the_game_row_switches_to_the_other_game(cx: &mut TestAppContext) {
    let Some((_fixture, app, visual)) = open_switcher_shell("switcher_game", cx) else {
        return;
    };
    let session = app.read_with(visual, |app, _| app.session().clone());
    session.update(visual, |session, cx| session.new_build(Game::Poe1, cx));
    visual.run_until_parked();
    let game = |visual: &mut VisualTestContext| session.read_with(visual, |s, _| s.active_game());

    visual.simulate_keystrokes("secondary-k");
    visual.run_until_parked();
    visual.simulate_input("switch to poe");
    visual.run_until_parked();
    assert_eq!(shown_titles(&app, visual), ["Switch to PoE 2"]);
    let groups = visual.update(|_, cx| {
        app.read(cx)
            .quick_switcher()
            .map(|switcher| switcher.read(cx).shown_groups())
    });
    assert_eq!(groups, Some(vec![SwitcherGroup::Command]), "one header");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert_eq!(game(visual), Game::Poe2);

    run_switcher("switch to poe 1", "enter", visual);
    assert_eq!(game(visual), Game::Poe1);
}
