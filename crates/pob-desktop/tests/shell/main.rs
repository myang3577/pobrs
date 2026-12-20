//! GPUI interaction tests for the `pob-desktop` shell, actions, close guard, game switching,
//! background evaluation, startup build restore, and asset loading.

mod activity;
mod agents;
mod builds;
mod crash;
mod header_controls;
mod help;
#[path = "../support/keys.rs"]
mod keys;
mod list_scroll;
mod loadouts;
mod regressions;
#[path = "../support/scroll.rs"]
mod scroll;
mod sets;
mod shortcuts;
mod similar_builds;
#[path = "../support/mod.rs"]
mod support;
#[path = "../support/text.rs"]
mod text;
mod unsaved;
mod windows;

use std::path::Path;

use gpui::{AssetSource, Entity, Keystroke, Modifiers, TestAppContext, VisualTestContext};
use pob_core::Game;
use pob_desktop::actions::{Redo, Save, ToggleAbout, Undo};
use pob_desktop::assets::asset_path;
use pob_desktop::{DesktopApp, GameAssets, SessionController};
use pob_fixtures::{DesktopFixture, write_desktop_asset};
use pob_session::{SessionKind, Sessions};
pub(crate) use support::{new_fixture, open_shell, write_both_games};

/// The shell of `fixture` on a build with an unsaved change: level 42.
pub(crate) fn open_dirty_shell<'a>(
    fixture: &DesktopFixture,
    cx: &'a mut TestAppContext,
) -> (
    Entity<DesktopApp>,
    Entity<SessionController>,
    &'a mut VisualTestContext,
) {
    let data_dir = write_both_games(fixture);
    let (app, session, visual) = open_shell(fixture, data_dir, cx);
    session.update(visual, |s, cx| {
        s.set_build_header(Some(42), "Marauder".to_owned(), None, None, cx);
    });
    visual.run_until_parked();
    (app, session, visual)
}

/// Clicks the element `selector`, which must show.
pub(crate) fn click(visual: &mut VisualTestContext, selector: &'static str) {
    let _ = visual.refresh();
    let bounds = visual.debug_bounds(selector);
    assert!(bounds.is_some(), "{selector} shows");
    if let Some(bounds) = bounds {
        visual.simulate_click(bounds.center(), Modifiers::default());
    }
    visual.run_until_parked();
}

/// The action of the first binding of `key` where the focus is.
pub(crate) fn bound_action(
    key: &'static str,
    visual: &mut VisualTestContext,
) -> Option<&'static str> {
    visual.update(|window, cx| {
        let keystroke = Keystroke::parse(key).ok()?;
        let keymap = cx.key_bindings();
        let keymap = keymap.borrow();
        let (matches, _) = keymap.bindings_for_input(&[keystroke], &window.context_stack());
        matches.first().map(|binding| binding.action().name())
    })
}

pub(crate) fn seed_saved_build(
    fixture: &DesktopFixture,
    data_dir: &Path,
    game: Game,
    level: Option<u32>,
    name: &str,
) {
    let sessions = Sessions::new(fixture.root(), pob_session::assets::AssetStore::default());
    sessions.load_game_data(&Ok(data_dir.to_path_buf()));
    let (_, seed) = sessions.open(SessionKind::Window, Game::Poe1);
    if game != Game::Poe1 {
        assert!(seed.switch_game(game).is_ok());
    }
    if level.is_some() {
        assert!(seed.set_build_header(level, "Marauder", None, None).is_ok());
    }
    assert!(seed.save_build(name).is_ok());
}

pub(crate) fn level_and_history(
    session: &Entity<SessionController>,
    visual: &VisualTestContext,
) -> (u32, bool, bool) {
    session.read_with(visual, |s, _| {
        s.build().map_or((0, false, false), |b| {
            (b.level, b.session.can_undo, b.session.can_redo)
        })
    })
}

#[gpui::test]
fn background_evaluate_updates_sidebar(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("bg_eval") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_app, session, visual) = open_shell(&fixture, data_dir, cx);

    let (loaded_poe1, evaluated, player_blocks) = session.read_with(visual, |s, _| {
        let loaded = s.is_data_loaded(Game::Poe1);
        let build = s.build();
        let evaluated = build.is_some_and(|b| b.evaluated);
        let blocks = build.map_or(0, |b| b.sidebar.player.len());
        (loaded, evaluated, blocks)
    });
    assert!(loaded_poe1, "PoE 1 game data should load on startup");
    assert!(evaluated, "background evaluate should complete");
    assert!(
        player_blocks > 0,
        "sidebar should receive evaluated stat blocks"
    );
}

#[gpui::test]
fn undo_and_redo_through_actions(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("undo_redo") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_app, session, visual) = open_shell(&fixture, data_dir, cx);

    let initial_level = session.read_with(visual, |s, _| s.build().map(|b| b.level));
    assert_eq!(initial_level, Some(1));

    session.update(visual, |s, cx| {
        s.set_build_header(Some(50), "Marauder".to_owned(), None, None, cx);
    });
    visual.run_until_parked();
    assert_eq!(level_and_history(&session, visual), (50, true, false));

    visual.dispatch_action(Undo);
    visual.run_until_parked();
    assert_eq!(level_and_history(&session, visual), (1, false, true));

    visual.dispatch_action(Redo);
    visual.run_until_parked();
    assert_eq!(level_and_history(&session, visual), (50, true, false));
}

#[gpui::test]
fn close_guard_asks_when_dirty_and_closes_when_clean(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("close_guard") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);

    // A clean build closes immediately without prompting.
    assert!(visual.simulate_close(), "clean build must allow closing");
    assert!(!app.read_with(visual, |view, _| view.is_unsaved_prompt_open()));

    // Edit the build to make it dirty.
    session.update(visual, |s, cx| {
        s.set_build_header(Some(42), "Marauder".to_owned(), None, None, cx);
    });
    visual.run_until_parked();
    assert!(session.read_with(visual, |s, _| s.is_dirty()));

    // Closing a dirty build is blocked and opens the unsaved-changes modal.
    assert!(!visual.simulate_close(), "dirty build must block close");
    visual.run_until_parked();
    assert!(app.read_with(visual, |view, _| view.is_unsaved_prompt_open()));

    // Canceling closes the modal and keeps guarding future close requests.
    app.update(visual, DesktopApp::cancel_pending_guard);
    visual.run_until_parked();
    assert!(!app.read_with(visual, |view, _| view.is_unsaved_prompt_open()));
    assert!(
        !visual.simulate_close(),
        "close must prompt again after cancel"
    );
    visual.run_until_parked();
    assert!(app.read_with(visual, |view, _| view.is_unsaved_prompt_open()));

    // Discarding confirms the close guard and closes the window.
    app.update_in(visual, |view, window, cx| {
        view.discard_pending_guard(window, cx);
    });
    visual.run_until_parked();
    assert!(!app.read_with(visual, |view, _| view.is_unsaved_prompt_open()));
}

#[gpui::test]
fn game_switch_updates_header_and_sidebar(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("game_switch") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);

    assert_eq!(
        session.read_with(visual, |s, _| s.active_game()),
        Game::Poe1
    );

    // Clean switch moves directly to PoE 2 and evaluates the new build.
    app.update(visual, |view, cx| {
        view.request_switch_game(Game::Poe2, cx);
    });
    visual.run_until_parked();

    let (game, evaluated, sidebar_non_empty) = session.read_with(visual, |s, _| {
        let game = s.active_game();
        let build = s.build();
        let evaluated = build.is_some_and(|b| b.evaluated && b.game == Game::Poe2);
        let non_empty = build.is_some_and(|b| !b.sidebar.player.is_empty());
        (game, evaluated, non_empty)
    });
    assert_eq!(game, Game::Poe2);
    assert!(evaluated);
    assert!(sidebar_non_empty);

    // Dirty switch prompts before switching back to PoE 1.
    session.update(visual, |s, cx| {
        s.run_edit(|session| session.update_notes("Draft".to_owned()), cx);
    });
    visual.run_until_parked();
    app.update(visual, |view, cx| {
        view.request_switch_game(Game::Poe1, cx);
    });
    visual.run_until_parked();
    assert!(app.read_with(visual, |view, _| view.is_unsaved_prompt_open()));
    assert_eq!(
        session.read_with(visual, |s, _| s.active_game()),
        Game::Poe2
    );

    // Discarding proceeds with the game switch.
    app.update_in(visual, |view, window, cx| {
        view.discard_pending_guard(window, cx);
    });
    visual.run_until_parked();
    assert_eq!(
        session.read_with(visual, |s, _| s.active_game()),
        Game::Poe1
    );
}

#[gpui::test]
fn last_saved_build_reopens_at_launch(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("reopen_last") else {
        return;
    };
    let data_dir = write_both_games(&fixture);

    // First session: create a PoE 2 build at level 77 and save it.
    seed_saved_build(&fixture, &data_dir, Game::Poe2, Some(77), "Saved Witch");

    // Second session: launching DesktopApp reopens "Saved Witch" automatically.
    let (_app, session, visual) = open_shell(&fixture, data_dir, cx);
    let (game, level, name) = session.read_with(visual, |s, _| {
        s.build().map_or((Game::Poe1, 0, None), |b| {
            (b.game, b.level, b.session.active_build_name.clone())
        })
    });
    assert_eq!(game, Game::Poe2);
    assert_eq!(level, 77);
    assert_eq!(name.as_deref(), Some("Saved Witch"));
}

#[gpui::test]
fn about_modal_toggles_through_action(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("about_modal") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (app, _session, visual) = open_shell(&fixture, data_dir, cx);

    assert!(!app.read_with(visual, |view, _| view.is_about_open()));
    visual.dispatch_action(ToggleAbout);
    visual.run_until_parked();
    assert!(app.read_with(visual, |view, _| view.is_about_open()));

    visual.dispatch_action(ToggleAbout);
    visual.run_until_parked();
    assert!(!app.read_with(visual, |view, _| view.is_about_open()));
}

#[test]
fn game_assets_loads_resolved_asset() {
    let Some(fixture) = new_fixture("assets") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let expected = b"\x89PNG\r\n\x1a\ntest";
    assert!(write_desktop_asset(&data_dir, Game::Poe1, "sprites/test.png", expected).is_ok());

    let sessions = Sessions::new(fixture.root(), pob_session::assets::AssetStore::default());
    sessions.load_game_data(&Ok(data_dir));
    let source = GameAssets::new(sessions.assets().clone());

    let loaded = source.load(&asset_path(Game::Poe1, "sprites/test.png"));
    assert!(loaded.is_ok());
    assert_eq!(loaded.ok().flatten().as_deref(), Some(expected.as_slice()));

    let missing = source.load(&asset_path(Game::Poe1, "sprites/missing.png"));
    assert!(missing.is_ok());
    assert!(missing.ok().flatten().is_none());
}

#[gpui::test]
fn failed_edit_sets_error_banner_and_next_edit_clears_it(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("error_banner") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let (_app, session, visual) = open_shell(&fixture, data_dir, cx);

    assert!(session.read_with(visual, |s, _| s.error().is_none()));

    session.update(visual, |s, cx| {
        s.set_build_header(Some(50), "NonexistentClass".to_owned(), None, None, cx);
    });
    visual.run_until_parked();
    assert!(session.read_with(visual, |s, _| s.error().is_some()));

    session.update(visual, |s, cx| {
        s.set_build_header(Some(50), "Marauder".to_owned(), None, None, cx);
    });
    visual.run_until_parked();
    assert!(session.read_with(visual, |s, _| s.error().is_none()));
}

#[gpui::test]
fn save_action_saves_named_build_and_clears_dirty(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("save_action") else {
        return;
    };
    let data_dir = write_both_games(&fixture);

    // Seed a named build so Save writes directly to its file.
    seed_saved_build(&fixture, &data_dir, Game::Poe1, None, "Named Build");

    let (_app, session, visual) = open_shell(&fixture, data_dir, cx);
    assert!(!session.read_with(visual, |s, _| s.is_dirty()));

    session.update(visual, |s, cx| {
        s.run_edit(
            |session| session.update_notes("Updated notes".to_owned()),
            cx,
        );
    });
    visual.run_until_parked();
    assert!(session.read_with(visual, |s, _| s.is_dirty()));

    visual.dispatch_action(Save);
    visual.run_until_parked();
    assert!(!session.read_with(visual, |s, _| s.is_dirty()));
}
