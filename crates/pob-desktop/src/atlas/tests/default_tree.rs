//! The atlas tree of a new window: the new unsaved atlas tree for `PoE` 1 and `PoE` 2, and the
//! load status before the game data loads.

use gpui::{AppContext, TestAppContext, VisualTestContext};
use pob_build::atlas::AtlasVariant;
use pob_core::Game;
use pob_session::assets::AssetStore;
use pob_session::{SessionKind, Sessions};

use super::{atlas_parts, more_menu, open_atlas_shell, open_game_window, settle, snapshot};
use crate::actions::{OpenBuildList, SelectPage};
use crate::rail::ToolId;
use crate::session::GameDataLoad;
use crate::tabs::test_support::{new_fixture, write_atlas_data, write_both_games};
use crate::widgets::context_menu::test_support::entry;
use crate::{DesktopApp, Documents, SessionController, StartupBuild};

/// The position of the Atlas page.
const ATLAS: usize = 8;

#[gpui::test]
fn a_new_window_opens_the_atlas_tool_on_an_unsaved_tree(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_shell("atlas_window_new_window", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);
    visual.dispatch_action(SelectPage(ATLAS));
    settle(visual);
    assert!(visual.debug_bounds("atlas-workspace").is_some());
    assert!(visual.debug_bounds("atlas-loading").is_none());
    let opened = snapshot(&app, visual);
    assert_eq!(opened.saved_name, None);
    assert_eq!(opened.tree.variant, AtlasVariant::Standard);
    assert!(!opened.is_dirty);
    assert!(visual.debug_bounds("rail-dirty-atlas").is_none());
    assert_eq!(
        visual.window_title().as_deref(),
        Some("Unnamed atlas tree · w1")
    );
    // A link at startup still reuses the window: the untouched default tree does not count.
    let (controller, _) = atlas_parts(&app, visual);
    assert!(controller.read_with(visual, |c, _| c.has_document() && c.is_untouched()));

    // Mod+O opens the Atlas home page, and Escape returns to the same tree.
    visual.dispatch_action(OpenBuildList);
    settle(visual);
    assert!(app.read_with(visual, |app, _| app.is_tool_home_open(ToolId::Atlas)));
    visual.simulate_keystrokes("escape");
    settle(visual);
    assert!(app.read_with(visual, |app, _| !app.is_tool_home_open(ToolId::Atlas)));
    assert_eq!(snapshot(&app, visual), opened);

    // The untouched tree does not ask before the window closes.
    assert!(visual.simulate_close());
    assert!(!app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
}

#[gpui::test]
fn the_atlas_tool_shows_the_load_status_until_the_game_data_loads(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("atlas_window_loading") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    write_atlas_data(&data_dir);
    assert!(cx.update(rubigo::init).is_ok());
    cx.update(crate::actions::bind_keys);
    let sessions = Sessions::new(fixture.root(), AssetStore::default());
    let (_, build_session) = sessions.open(SessionKind::Window, Game::Poe1);
    let game_data = GameDataLoad::new(sessions, Ok(data_dir));
    // The game data loads on the background executor, which runs only when the test parks;
    // `add_window` does not park.
    let handle = cx.add_window(|window, cx| {
        let session =
            cx.new(|cx| SessionController::new(build_session, game_data, StartupBuild::New, cx));
        DesktopApp::new(Documents::new(session, cx), window, cx)
    });
    let Ok(app) = handle.root(cx) else {
        unreachable!("the window has its app");
    };
    let visual = &mut VisualTestContext::from_window(handle.into(), cx);
    app.update_in(visual, |app, window, cx| {
        app.select_tool(ToolId::Atlas, window, cx);
    });
    let _ = visual.refresh();
    assert!(visual.debug_bounds("atlas-loading").is_some());
    assert!(visual.debug_bounds("atlas-home-title").is_none());
    let (controller, _) = atlas_parts(&app, visual);
    assert!(!controller.read_with(visual, |c, _| c.has_document()));
    assert_eq!(visual.window_title().as_deref(), Some("w1"));

    settle(visual);
    assert!(visual.debug_bounds("atlas-loading").is_none());
    assert!(visual.debug_bounds("atlas-workspace").is_some());
    assert!(!snapshot(&app, visual).is_dirty);
    assert_eq!(
        visual.window_title().as_deref(),
        Some("Unnamed atlas tree · w1")
    );
}

#[gpui::test]
fn a_poe2_window_starts_a_new_poe2_atlas_tree(cx: &mut TestAppContext) {
    let Some((_fixture, (app, session, mut visual))) =
        open_game_window("atlas_window_poe2", Game::Poe2, cx)
    else {
        return;
    };
    let visual = &mut visual;
    app.update_in(visual, |app, window, cx| {
        app.select_tool(ToolId::Atlas, window, cx);
    });
    settle(visual);
    assert_eq!(
        session.read_with(visual, |s, _| s.active_game()),
        Game::Poe2
    );
    assert!(visual.debug_bounds("atlas-workspace").is_some());
    assert!(visual.debug_bounds("atlas-toolbar").is_some());
    assert!(visual.debug_bounds("atlas-tree-pills").is_some());
    let (_, workspace) = atlas_parts(&app, visual);
    let menu = more_menu(&workspace, visual);
    assert!(entry(&menu, "Ruthless tree").is_err());
    assert!(visual.debug_bounds("atlas-copy-code").is_some());
    assert!(visual.debug_bounds("atlas-open-url").is_none());

    let opened = snapshot(&app, visual);
    assert_eq!(opened.tree.game, Game::Poe2);
    assert_eq!(opened.tree.tree_version, "1_0");
    assert_eq!(opened.tree.variant, AtlasVariant::Standard);
    assert_eq!(opened.saved_name, None);
    assert!(!opened.is_dirty);
    assert_eq!(opened.points.used, 0);
    assert_eq!(opened.points.budget, 269);
    assert_eq!(opened.tree_points.len(), 7);
    assert_eq!(
        visual.window_title().as_deref(),
        Some("Unnamed atlas tree · w1")
    );
}
