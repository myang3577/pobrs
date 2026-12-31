//! The one shortcut scheme of the app: "Mod" is Cmd on macOS and Ctrl elsewhere. Each action has
//! one key in every view, and the upstream keys that pobrs dropped have no binding.

use gpui::{Action, Entity, TestAppContext, VisualTestContext};
use pob_desktop::actions::{
    CloseBuild, CopyObject, FocusSearch, GoBack, GoForward, OpenBuildList, PasteObject, Redo, Save,
    SaveAs, SelectPage, Undo,
};
use pob_desktop::{DesktopApp, TabId};
use rubigo::OpenContextMenu;

use super::super::click;
use super::{bound_action, open_shell, write_both_games};
use crate::support::app::new_fixture;

/// The key of "Mod" plus `key`: `mac` on macOS, `other` elsewhere.
const fn with_mod(mac: &'static str, other: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        mac
    } else {
        other
    }
}

#[gpui::test]
fn each_action_has_one_key_in_every_view(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("shortcut_scheme") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);
    let keys: [(&str, &dyn Action); 15] = [
        (with_mod("cmd-s", "ctrl-s"), &Save),
        (with_mod("cmd-shift-s", "ctrl-shift-s"), &SaveAs),
        (with_mod("cmd-o", "ctrl-o"), &OpenBuildList),
        (with_mod("cmd-[", "alt-left"), &GoBack),
        (with_mod("cmd-]", "alt-right"), &GoForward),
        (with_mod("cmd-1", "ctrl-1"), &SelectPage(0)),
        (with_mod("cmd-9", "ctrl-9"), &SelectPage(8)),
        (with_mod("cmd-z", "ctrl-z"), &Undo),
        (with_mod("cmd-shift-z", "ctrl-shift-z"), &Redo),
        (with_mod("cmd-f", "ctrl-f"), &FocusSearch),
        (with_mod("cmd-c", "ctrl-c"), &CopyObject),
        (with_mod("cmd-v", "ctrl-v"), &PasteObject),
        ("ctrl-w", &CloseBuild),
        ("shift-f10", &OpenContextMenu),
        ("menu", &OpenContextMenu),
    ];
    for tab in [TabId::Tree, TabId::Skills, TabId::Items, TabId::Calcs] {
        show_tab_unfocused(&app, tab, visual);
        for (key, action) in keys {
            assert_eq!(
                bound_action(key, visual),
                Some(action.name()),
                "{key} on {tab:?}"
            );
        }
    }
}

/// macOS has no Ctrl form of a Mod key. Ctrl+W stays Close Build, as upstream.
#[cfg(target_os = "macos")]
#[gpui::test]
fn macos_mod_keys_have_no_ctrl_form(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("shortcut_macos_ctrl") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);
    let ctrl_forms = [
        "ctrl-s",
        "ctrl-shift-s",
        "ctrl-o",
        "ctrl-1",
        "ctrl-2",
        "ctrl-3",
        "ctrl-4",
        "ctrl-5",
        "ctrl-6",
        "ctrl-7",
        "ctrl-z",
        "ctrl-shift-z",
        "ctrl-y",
        "ctrl-f",
        "ctrl-c",
        "ctrl-v",
        "ctrl-q",
        "ctrl-n",
    ];
    for tab in [TabId::Tree, TabId::Notes, TabId::Items] {
        show_tab_unfocused(&app, tab, visual);
        for key in ctrl_forms {
            assert_eq!(bound_action(key, visual), None, "{key} on {tab:?}");
        }
        assert_eq!(bound_action("ctrl-w", visual), Some(CloseBuild.name()));
    }
}

#[gpui::test]
fn the_dropped_upstream_keys_have_no_binding(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("shortcut_dropped") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);
    let dropped = [
        "ctrl-i", "ctrl-m", "ctrl-d", "p", "up", "down", "f1", "?", "/",
    ];
    for tab in [TabId::Tree, TabId::Skills, TabId::Items] {
        show_tab_unfocused(&app, tab, visual);
        for key in dropped {
            assert_eq!(bound_action(key, visual), None, "{key} on {tab:?}");
        }
    }
}

#[gpui::test]
fn mod_o_opens_builds_home_and_mod_shift_s_saves_as(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("shortcut_open_save_as") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);
    visual.simulate_keystrokes(with_mod("cmd-o", "ctrl-o"));
    visual.run_until_parked();
    assert!(app.read_with(visual, |app, _| app.builds_home().is_some()));
    assert!(!app.read_with(visual, DesktopApp::has_open_modal));
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(!app.read_with(visual, |app, _| app.is_builds_home_open()));

    visual.simulate_keystrokes(with_mod("cmd-shift-s", "ctrl-shift-s"));
    visual.run_until_parked();
    assert!(app.read_with(visual, |app, _| app.save_as_modal().is_some()));
}

#[gpui::test]
fn items_and_tree_key_routing_stay_off_while_builds_home_is_open(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("shortcut_home_isolation") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);
    app.update(visual, |app, cx| app.select_tab(TabId::Items, cx));
    visual.run_until_parked();
    assert!(
        bound_action("e", visual).is_some(),
        "Items tab binds e while visible"
    );

    app.update_in(visual, |app, window, cx| {
        app.open_builds_home(None, window, cx);
    });
    visual.run_until_parked();
    assert_eq!(
        bound_action("e", visual),
        None,
        "Items tab key routing must not fire while Builds home is shown"
    );
}

#[gpui::test]
fn mod_z_and_mod_shift_z_still_work_after_header_undo_or_redo_disables(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("shortcut_header_undo_focus") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_app, session, visual) = open_shell(&fixture, data_dir, cx);
    session.update(visual, |s, cx| {
        s.run_edit(|session| session.update_notes("Edited".to_owned()), cx);
    });
    visual.run_until_parked();
    assert!(session.read_with(visual, |s, _| s.build().is_some_and(|b| b.session.can_undo)));

    // Clicking Undo disables the Undo button; Mod+Shift+Z must still route without another click.
    click(visual, "header-undo");
    visual.run_until_parked();
    assert!(session.read_with(visual, |s, _| {
        s.build().is_some_and(|b| !b.session.can_undo)
    }));
    assert!(session.read_with(visual, |s, _| s.build().is_some_and(|b| b.session.can_redo)));

    visual.simulate_keystrokes(with_mod("cmd-shift-z", "ctrl-shift-z"));
    visual.run_until_parked();
    assert!(
        session.read_with(visual, |s, _| s.build().is_some_and(|b| b.session.can_undo)),
        "Mod+Shift+Z must redo after header Undo disables"
    );

    // Clicking Undo then Redo disables the Redo button; Mod+Z must still route without a click.
    click(visual, "header-undo");
    visual.run_until_parked();
    click(visual, "header-redo");
    visual.run_until_parked();
    assert!(session.read_with(visual, |s, _| {
        s.build().is_some_and(|b| !b.session.can_redo)
    }));

    visual.simulate_keystrokes(with_mod("cmd-z", "ctrl-z"));
    visual.run_until_parked();
    assert!(
        session.read_with(visual, |s, _| s
            .build()
            .is_some_and(|b| !b.session.can_undo)),
        "Mod+Z must undo after header Redo disables"
    );
}

/// Selects `tab` and takes the focus away, so that only the shell keys apply.
fn show_tab_unfocused(app: &Entity<DesktopApp>, tab: TabId, visual: &mut VisualTestContext) {
    app.update(visual, |app, cx| app.select_tab(tab, cx));
    visual.run_until_parked();
    visual.update(gpui::Window::blur);
    visual.run_until_parked();
}
