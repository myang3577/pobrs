//! Integration tests for the vertical tool rail, tool switching, shortcuts, dirty dots, window
//! titles, agent toast switching, and per-tool key isolation.

use gpui::{
    AnyWindowHandle, Modifiers, MouseButton, SystemWindowTab, SystemWindowTabController,
    TestAppContext, VisualTestContext,
};
use pob_core::Game;
use pob_desktop::actions::{OpenBuildList, Redo, Save, SelectAtlasTool, SelectBuildsTool, Undo};
use pob_desktop::{DesktopApp, StartupBuild, TabId, ToolId};
use rubigo::Toasts;

use super::agents::{AgentWindow, notify_agent_change, open_agent_window};
use super::{
    bound_action, click, level_and_history, open_shell, seed_saved_build, write_both_games,
};
use crate::support::app::{init_app, new_fixture, offline, open_app_window, write_atlas_data};

const fn with_mod(mac: &'static str, other: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        mac
    } else {
        other
    }
}

#[gpui::test]
fn switching_tools_keeps_builds_document_undo_history_and_home_state(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("rail_switch_state") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);

    // Edit build so it has undo history.
    session.update(visual, |s, cx| {
        s.set_build_header(Some(42), "Marauder".to_owned(), None, None, cx);
    });
    visual.run_until_parked();
    assert_eq!(level_and_history(&session, visual), (42, true, false));

    // Switch to Atlas via the rail.
    click(visual, "rail-item-atlas");
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Atlas
    );
    // The fixture data has no Atlas tree, so the tool shows the load status.
    let _ = visual.refresh();
    assert!(visual.debug_bounds("atlas-loading").is_some());
    assert!(visual.debug_bounds("header-build-name").is_none());

    // Undo / Redo / Save on Atlas do not affect the Builds document or its undo history.
    visual.dispatch_action(Undo);
    visual.dispatch_action(Redo);
    visual.dispatch_action(Save);
    visual.run_until_parked();
    assert_eq!(level_and_history(&session, visual), (42, true, false));
    assert!(!app.read_with(visual, |app, _| app.is_save_as_open()));

    // Switch back to Builds: document and undo history are preserved.
    click(visual, "rail-item-builds");
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Builds
    );
    visual.dispatch_action(Undo);
    visual.run_until_parked();
    assert_eq!(level_and_history(&session, visual).0, 1);
    assert!(level_and_history(&session, visual).2);
    visual.dispatch_action(Redo);
    visual.run_until_parked();
    assert_eq!(level_and_history(&session, visual).0, 42);

    // Open Builds home, switch to Atlas, and return: Builds home stays open.
    click(visual, "rail-item-builds");
    assert!(app.read_with(visual, |app, _| app.is_builds_home_open()));
    click(visual, "rail-item-atlas");
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Atlas
    );
    click(visual, "rail-item-builds");
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Builds
    );
    assert!(app.read_with(visual, |app, _| app.is_builds_home_open()));
}

#[gpui::test]
fn active_rail_click_opens_builds_home_and_returns_to_document(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("rail_active_click") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);

    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Builds
    );
    assert!(!app.read_with(visual, |app, _| app.is_builds_home_open()));

    // Clicking the active Builds icon opens Builds home.
    click(visual, "rail-item-builds");
    assert!(app.read_with(visual, |app, _| app.is_builds_home_open()));

    // Clicking it again returns to the open build document.
    click(visual, "rail-item-builds");
    assert!(!app.read_with(visual, |app, _| app.is_builds_home_open()));
}

#[gpui::test]
fn cmd_and_ctrl_shortcuts_switch_tools_and_mod_o_opens_active_tool_home(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("rail_shortcuts") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);

    // Ctrl+2 / Ctrl+1 switch tools on every platform.
    visual.simulate_keystrokes("ctrl-2");
    visual.run_until_parked();
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Atlas
    );

    visual.simulate_keystrokes("ctrl-1");
    visual.run_until_parked();
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Builds
    );

    // Mod+2 / Mod+1 switch tools (Cmd on macOS, Ctrl elsewhere).
    visual.simulate_keystrokes(with_mod("cmd-2", "ctrl-2"));
    visual.run_until_parked();
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Atlas
    );

    // Mod+O while on Atlas opens Atlas home without switching to Builds.
    visual.simulate_keystrokes(with_mod("cmd-o", "ctrl-o"));
    visual.run_until_parked();
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Atlas
    );
    assert!(!app.read_with(visual, |app, _| app.is_builds_home_open()));

    // Switch back to Builds with Mod+1 and open Builds home with Mod+O.
    visual.simulate_keystrokes(with_mod("cmd-1", "ctrl-1"));
    visual.run_until_parked();
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Builds
    );
    visual.dispatch_action(OpenBuildList);
    visual.run_until_parked();
    assert!(app.read_with(visual, |app, _| app.is_builds_home_open()));
}

#[gpui::test]
fn rail_dirty_dot_tracks_builds_unsaved_state(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("rail_dirty_dot") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    seed_saved_build(&fixture, &data_dir, Game::Poe1, None, "Named Build");
    let (_, session, visual) = open_shell(&fixture, data_dir, cx);

    let _ = visual.refresh();
    assert!(visual.debug_bounds("rail-dirty-builds").is_none());
    assert!(visual.debug_bounds("rail-dirty-atlas").is_none());

    session.update(visual, |s, cx| {
        s.run_edit(|session| session.update_notes("Dirty".to_owned()), cx);
    });
    visual.run_until_parked();
    let _ = visual.refresh();
    assert!(visual.debug_bounds("rail-dirty-builds").is_some());
    assert!(visual.debug_bounds("rail-dirty-atlas").is_none());

    visual.dispatch_action(Save);
    visual.run_until_parked();
    let _ = visual.refresh();
    assert!(visual.debug_bounds("rail-dirty-builds").is_none());
}

#[gpui::test]
fn window_and_tab_title_follow_active_tool_with_session_suffix(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("rail_window_title") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    write_atlas_data(&data_dir);
    let _sessions = init_app(&fixture, data_dir, offline(), cx);
    let (_, _, visual1) = open_app_window(Game::Poe1, StartupBuild::New, cx);
    let handle1 = visual1.update(|window, _| window.window_handle());
    let (_, _, visual2) = open_app_window(Game::Poe1, StartupBuild::New, cx);
    let handle2 = visual2.update(|window, _| window.window_handle());

    let mut v1 = VisualTestContext::from_window(handle1, cx);
    let mut v2 = VisualTestContext::from_window(handle2, cx);

    let tabs = [handle1, handle2].map(|handle| {
        let title = if handle == handle1 {
            v1.window_title().unwrap_or_default()
        } else {
            v2.window_title().unwrap_or_default()
        };
        SystemWindowTab::new(title.into(), handle)
    });
    cx.update(|cx| SystemWindowTabController::sync_tab_group(cx, tabs.into()));
    cx.run_until_parked();

    assert_eq!(
        v1.window_title().as_deref(),
        Some("New Marauder build · w1")
    );

    v1.dispatch_action(SelectAtlasTool);
    cx.run_until_parked();
    assert_eq!(
        v1.window_title().as_deref(),
        Some("Unnamed atlas tree · w1")
    );
    let tab_title = cx.update(|cx| {
        cx.global::<SystemWindowTabController>()
            .tabs(handle1.window_id())
            .and_then(|tabs| tabs.first().map(|tab| tab.title.to_string()))
    });
    assert_eq!(tab_title.as_deref(), Some("Unnamed atlas tree · w1"));

    v1.dispatch_action(SelectBuildsTool);
    cx.run_until_parked();
    assert_eq!(
        v1.window_title().as_deref(),
        Some("New Marauder build · w1")
    );
}

#[gpui::test]
fn agent_toast_view_switches_from_atlas_to_builds_agent_tab(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("rail_agent_toast_view") else {
        return;
    };
    let sessions = init_app(&fixture, write_both_games(&fixture), offline(), cx);
    let Ok(AgentWindow {
        app,
        visual,
        session,
        ..
    }) = open_agent_window(&sessions, cx)
    else {
        return;
    };

    click(visual, "rail-item-atlas");
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Atlas
    );

    notify_agent_change(&session, "Agent edit", Vec::new());
    visual.run_until_parked();
    let window_id = visual.update(|window, _| window.window_handle().window_id());
    assert_eq!(
        visual.update(|_, cx| Toasts::messages(window_id, cx).len()),
        1
    );

    // Click the toast's "View" action button (first toast has id 1).
    let _ = visual.refresh();
    let view_btn = visual.debug_bounds("toast-action-1");
    assert!(view_btn.is_some(), "toast View button should render");
    if let Some(bounds) = view_btn {
        visual.simulate_click(bounds.center(), Modifiers::none());
        visual.run_until_parked();
    }

    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Builds
    );
    assert!(!app.read_with(visual, |app, _| app.is_builds_home_open()));
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tab()),
        Some(TabId::Agent)
    );
}

#[gpui::test]
fn items_and_tree_key_routing_stay_off_when_atlas_is_active(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("rail_key_routing") else {
        return;
    };
    let (app, _, visual) = open_shell(&fixture, write_both_games(&fixture), cx);

    visual.dispatch_action(SelectAtlasTool);
    visual.run_until_parked();
    assert_eq!(bound_action("e", visual), None);

    app.update(visual, |app, cx| app.select_tab(TabId::Items, cx));
    visual.run_until_parked();
    assert_eq!(bound_action("e", visual), Some("items::OpenHoveredItem"));

    visual.dispatch_action(SelectAtlasTool);
    visual.run_until_parked();
    assert_eq!(bound_action("e", visual), None);

    visual.dispatch_action(SelectBuildsTool);
    visual.run_until_parked();
    assert_eq!(bound_action("e", visual), Some("items::OpenHoveredItem"));
}

#[gpui::test]
fn right_click_open_in_new_window_on_atlas_opens_window_on_atlas(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("rail_open_new_window_atlas") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    write_atlas_data(&data_dir);
    let _sessions = init_app(&fixture, data_dir, offline(), cx);
    let (_, _, visual) = open_app_window(Game::Poe1, StartupBuild::New, cx);
    let first: AnyWindowHandle = visual.update(|window, _| window.window_handle());
    let mut v1 = VisualTestContext::from_window(first, cx);

    let _ = v1.refresh();
    let atlas_bounds = v1.debug_bounds("rail-item-atlas");
    assert!(atlas_bounds.is_some());
    if let Some(bounds) = atlas_bounds {
        v1.simulate_mouse_down(bounds.center(), MouseButton::Right, Modifiers::default());
        v1.simulate_mouse_up(bounds.center(), MouseButton::Right, Modifiers::default());
        v1.run_until_parked();
    }
    // Navigate to "Open in new window" (last enabled menu item) and confirm.
    v1.simulate_keystrokes("end");
    v1.simulate_keystrokes("enter");
    cx.run_until_parked();

    let second = cx
        .windows()
        .into_iter()
        .find(|handle| *handle != first)
        .and_then(|handle| handle.downcast::<DesktopApp>());
    assert!(second.is_some(), "a second window opens on Atlas");
    if let Some(second) = second {
        let mut v2 = VisualTestContext::from_window(second.into(), cx);
        v2.run_until_parked();
        let active_tool = second.read_with(&v2, |app, _| app.active_tool()).ok();
        assert_eq!(active_tool, Some(ToolId::Atlas));
        assert_eq!(
            v2.window_title().as_deref(),
            Some("Unnamed atlas tree · w2")
        );
    }
}

#[gpui::test]
fn mod_o_opens_the_atlas_home_where_mod_n_starts_an_atlas_tree(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("rail_atlas_mod_n") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    write_atlas_data(&data_dir);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);
    visual.dispatch_action(SelectAtlasTool);
    visual.run_until_parked();
    let windows_before = visual.windows().len();
    let tree_shows = |visual: &mut VisualTestContext| {
        let _ = visual.refresh();
        visual.debug_bounds("atlas-workspace").is_some()
    };
    assert!(tree_shows(visual), "the Atlas tool opens on its atlas tree");

    // Mod+O opens the Atlas home page, with the way back to the tree.
    visual.dispatch_action(OpenBuildList);
    visual.run_until_parked();
    let _ = visual.refresh();
    assert!(visual.debug_bounds("atlas-home-title").is_some());
    assert!(visual.debug_bounds("atlas-home-back").is_some());

    // On the Atlas home page, Mod+N starts a new atlas tree in this window.
    visual.simulate_keystrokes(with_mod("cmd-n", "ctrl-n"));
    visual.run_until_parked();
    assert_eq!(visual.windows().len(), windows_before);
    assert!(!app.read_with(visual, |app, _| app.is_tool_home_open(ToolId::Atlas)));
    assert!(tree_shows(visual), "Mod+N shows the new atlas tree");
    assert_eq!(
        visual.window_title().as_deref(),
        Some("Unnamed atlas tree · w1")
    );
}
