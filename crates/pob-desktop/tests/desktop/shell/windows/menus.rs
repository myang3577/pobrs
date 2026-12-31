//! The macOS menus and window keys: Cmd keys follow macOS.

use gpui::{Action, TestAppContext};
use pob_desktop::Page;
use pob_desktop::actions::{
    CloseWindow, Hide, HideOthers, MakeTextLarger, MakeTextSmaller, Minimize, ResetTextSize,
    ToggleFullScreen, Undo, ZoomWindow, in_text_control,
};
use pob_desktop::windows::menus;

use crate::shell::{
    bound_action, level_and_history, open_dirty_shell, open_shell, write_both_games,
};
use crate::support::app::new_fixture;

#[gpui::test]
fn the_menu_bar_has_the_standard_macos_menus(cx: &mut TestAppContext) {
    let all = cx.update(|cx| menus::menus(cx));
    let names: Vec<String> = all.iter().map(|menu| menu.name.to_string()).collect();
    assert_eq!(names, ["pobrs", "File", "Edit", "View", "Window"]);

    let view = all.iter().find(|menu| menu.name.as_ref() == "View");
    let view_items: Vec<Option<String>> = view.map_or_default(|menu| {
        menu.items
            .iter()
            .map(|item| match item {
                gpui::MenuItem::Action { name, .. } => Some(name.to_string()),
                gpui::MenuItem::Separator => None,
                _ => Some(String::new()),
            })
            .collect()
    });
    let pages = Page::all().map(|page| Some(page.label().to_owned()));
    let view = [
        None,
        Some("Back"),
        Some("Forward"),
        None,
        Some("Toggle Sidebar"),
        None,
        Some("Make Text Larger"),
        Some("Make Text Smaller"),
        Some("Reset Text Size"),
        None,
        Some("Enter Full Screen"),
    ];
    let view = view.map(|name| name.map(str::to_owned));
    assert_eq!(view_items, pages.chain(view).collect::<Vec<_>>());
}

#[gpui::test]
fn cmd_keys_follow_macos(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("macos_window_keys") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_, _, visual) = open_shell(&fixture, data_dir, cx);
    let keys: [(&str, &dyn Action); 9] = [
        ("cmd-+", &MakeTextLarger),
        ("cmd-=", &MakeTextLarger),
        ("cmd--", &MakeTextSmaller),
        ("cmd-0", &ResetTextSize),
        ("cmd-m", &Minimize),
        ("cmd-w", &CloseWindow),
        ("cmd-h", &Hide),
        ("alt-cmd-h", &HideOthers),
        ("ctrl-cmd-f", &ToggleFullScreen),
    ];
    for (key, action) in keys {
        assert_eq!(bound_action(key, visual), Some(action.name()), "{key}");
    }
    visual.update(|window, cx| {
        let actions: [&dyn Action; 4] = [&Minimize, &ZoomWindow, &ToggleFullScreen, &CloseWindow];
        for action in actions {
            assert!(window.is_action_available(action, cx), "{}", action.name());
        }
    });
}

#[gpui::test]
fn cmd_w_asks_before_it_closes_a_dirty_window(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("macos_cmd_w") else {
        return;
    };
    let (app, _, visual) = open_dirty_shell(&fixture, cx);
    visual.simulate_keystrokes("cmd-w");
    visual.run_until_parked();
    assert!(app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
}

#[gpui::test]
fn the_undo_item_edits_the_focused_text_field_and_else_the_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("macos_menu_undo") else {
        return;
    };
    let (_, session, visual) = open_dirty_shell(&fixture, cx);
    visual.simulate_keystrokes("cmd-f");
    visual.run_until_parked();
    assert!(visual.update(|window, _| in_text_control(window)));
    visual.dispatch_action(Undo);
    visual.run_until_parked();
    assert_eq!(level_and_history(&session, visual), (42, true, false));

    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(!visual.update(|window, _| in_text_control(window)));
    visual.dispatch_action(Undo);
    visual.run_until_parked();
    assert_eq!(level_and_history(&session, visual), (1, false, true));
}
