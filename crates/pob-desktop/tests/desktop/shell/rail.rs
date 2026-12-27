//! Integration tests for the rails, page and tool switching, shortcuts, dirty dots, window
//! titles, agent toast switching, and per-tool key isolation.

use gpui::{
    AnyWindowHandle, Modifiers, MouseButton, SystemWindowTab, SystemWindowTabController,
    TestAppContext, VisualTestContext,
};
use pob_core::Game;
use pob_desktop::actions::{ConnectAgent, OpenBuildList, Redo, Save, SelectPage, Undo};
use pob_desktop::header::HeaderPopover;
use pob_desktop::{DesktopApp, Page, StartupBuild, TabId, ToolId};
use rubigo::Toasts;

use super::agents::{AgentWindow, notify_agent_change, open_agent_window};
use super::{
    bound_action, click, level_and_history, open_shell, seed_saved_build, write_both_games,
};
use crate::support::app::{init_app, new_fixture, offline, open_app_window, write_atlas_data};

/// The positions of the Atlas, Tree, and Gear pages.
const ATLAS: usize = 8;
const TREE: usize = 0;
const GEAR: usize = 1;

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
        s.set_build_header(Some(42), None, cx);
    });
    visual.run_until_parked();
    assert_eq!(level_and_history(&session, visual), (42, true, false));

    // Switch to Atlas via the rail.
    click(visual, "rail-item-atlas");
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        Some(ToolId::Atlas)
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

    // Switch back to the build: document and undo history are preserved.
    click(visual, "rail-item-build");
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        Some(ToolId::Builds)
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
        Some(ToolId::Atlas)
    );
    click(visual, "rail-item-build");
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        Some(ToolId::Builds)
    );
    assert!(app.read_with(visual, |app, _| app.is_builds_home_open()));
}

#[gpui::test]
fn rail_pages_open_the_library_and_the_tabs_of_the_build(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("rail_pages") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);
    let page = |visual: &VisualTestContext| app.read_with(visual, |app, _| app.active_page());
    assert_eq!(page(visual), Some(Page::Tab(TabId::Tree)));

    click(visual, "rail-item-builds");
    assert_eq!(page(visual), Some(Page::Builds));
    assert!(visual.debug_bounds("header-build-name").is_none());
    click(visual, "rail-item-builds");
    assert_eq!(page(visual), Some(Page::Builds), "a second click stays");

    for (item, tab) in [
        ("rail-item-tree", TabId::Tree),
        ("rail-item-gear", TabId::Items),
        ("rail-item-skills", TabId::Skills),
        ("rail-item-config", TabId::Configuration),
        ("rail-item-calcs", TabId::Calcs),
        ("rail-item-compare", TabId::Compare),
        ("rail-item-party", TabId::Party),
        ("rail-item-notes", TabId::Notes),
    ] {
        click(visual, item);
        assert_eq!(page(visual), Some(Page::Tab(tab)));
    }
    assert!(visual.debug_bounds("header-build-name").is_some());
}

#[gpui::test]
fn page_keys_open_pages_and_mod_o_opens_the_library_of_the_active_tool(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("rail_shortcuts") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _, visual) = open_shell(&fixture, data_dir, cx);
    let press = |keys: &str, visual: &mut VisualTestContext| {
        visual.simulate_keystrokes(keys);
        visual.run_until_parked();
        app.read_with(visual, |app, _| app.active_page())
    };

    assert_eq!(press("secondary-2", visual), Some(Page::Tab(TabId::Items)));
    assert_eq!(press("secondary-8", visual), Some(Page::Tab(TabId::Notes)));

    // Mod+O while on Atlas opens Atlas home without switching to Builds.
    assert_eq!(press("secondary-9", visual), Some(Page::Atlas));
    assert_eq!(press("secondary-o", visual), Some(Page::Atlas));
    assert!(!app.read_with(visual, |app, _| app.is_builds_home_open()));

    assert_eq!(press("secondary-1", visual), Some(Page::Tab(TabId::Tree)));
    visual.dispatch_action(OpenBuildList);
    visual.run_until_parked();
    assert!(app.read_with(visual, |app, _| app.is_builds_home_open()));
}

/// A click on the other game switches the window and asks nothing, because each game keeps its
/// build. The dot shows the unsaved work of both games.
#[gpui::test]
fn the_game_switch_changes_games_and_shows_the_unsaved_work_of_each(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("rail_games") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    let game = |visual: &VisualTestContext| session.read_with(visual, |s, _| s.active_game());

    click(visual, "rail-game-poe1");
    assert_eq!(game(visual), Game::Poe1, "the open game stays");
    click(visual, "rail-game-poe2");
    assert_eq!(game(visual), Game::Poe2);

    session.update(visual, |s, cx| {
        s.set_build_header(Some(42), None, cx);
    });
    visual.run_until_parked();
    let _ = visual.refresh();
    assert!(visual.debug_bounds("rail-dirty-game").is_some());
    click(visual, "rail-game-poe1");
    assert!(!app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    assert_eq!(game(visual), Game::Poe1);
    let _ = visual.refresh();
    assert!(
        visual.debug_bounds("rail-dirty-game").is_some(),
        "the other game has unsaved work"
    );
    click(visual, "rail-game-poe2");
    let level = session.read_with(visual, |s, _| s.build().map(|build| build.level));
    assert_eq!(level, Some(42), "the build is as it was");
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

    v1.dispatch_action(SelectPage(ATLAS));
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

    v1.dispatch_action(SelectPage(TREE));
    cx.run_until_parked();
    assert_eq!(
        v1.window_title().as_deref(),
        Some("New Marauder build · w1")
    );
}

#[gpui::test]
fn the_agent_popover_opens_and_closes_on_the_page_that_shows(cx: &mut TestAppContext) {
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
        Some(ToolId::Atlas)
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

    let page = |visual: &VisualTestContext| app.read_with(visual, |app, _| app.active_page());
    let popover = |visual: &VisualTestContext| {
        app.read_with(visual, |app, cx| app.header().read(cx).popover())
    };
    assert_eq!(page(visual), Some(Page::Atlas));
    assert_eq!(popover(visual), Some(HeaderPopover::Agent));
    assert!(visual.debug_bounds("header-agent-panel").is_some());
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert_eq!(page(visual), Some(Page::Atlas));
    assert_eq!(popover(visual), None);

    click(visual, "rail-item-build");
    visual.dispatch_action(OpenBuildList);
    visual.run_until_parked();
    visual.dispatch_action(ConnectAgent);
    visual.run_until_parked();
    assert_eq!(page(visual), Some(Page::Builds));
    assert_eq!(popover(visual), Some(HeaderPopover::Agent));
}

#[gpui::test]
fn items_and_tree_key_routing_stay_off_when_atlas_is_active(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("rail_key_routing") else {
        return;
    };
    let (app, _, visual) = open_shell(&fixture, write_both_games(&fixture), cx);

    visual.dispatch_action(SelectPage(ATLAS));
    visual.run_until_parked();
    assert_eq!(bound_action("e", visual), None);

    app.update(visual, |app, cx| app.select_tab(TabId::Items, cx));
    visual.run_until_parked();
    assert_eq!(bound_action("e", visual), Some("items::OpenHoveredItem"));

    visual.dispatch_action(SelectPage(ATLAS));
    visual.run_until_parked();
    assert_eq!(bound_action("e", visual), None);

    visual.dispatch_action(SelectPage(GEAR));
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
        assert_eq!(active_tool, Some(Some(ToolId::Atlas)));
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
    visual.dispatch_action(SelectPage(ATLAS));
    visual.run_until_parked();
    let windows_before = visual.windows().len();
    let tree_shows = |visual: &mut VisualTestContext| {
        let _ = visual.refresh();
        visual.debug_bounds("atlas-workspace").is_some()
    };
    assert!(tree_shows(visual), "the Atlas tool opens on its atlas tree");

    // Mod+O opens the Atlas home page, and Escape returns to the tree.
    visual.dispatch_action(OpenBuildList);
    visual.run_until_parked();
    let _ = visual.refresh();
    assert!(visual.debug_bounds("atlas-home-title").is_some());
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(tree_shows(visual), "Escape shows the atlas tree again");
    visual.dispatch_action(OpenBuildList);
    visual.run_until_parked();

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
