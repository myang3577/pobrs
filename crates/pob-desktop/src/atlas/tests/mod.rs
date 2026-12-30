//! GPUI tests of the Atlas tool on the committed `PoE` 1 3.30 and `PoE` 2 1.0 Atlas trees: the
//! Atlas home page, the atlas tree window, the saved atlas trees across windows, `PoE` 2 multi-tree
//! pills, Masters, and `pobrs-atlas:` share codes, and the shell parts (guard, title, Save As, game
//! switches, and builds of the other game).

mod build_switch;
mod database;
mod default_tree;
mod game_switch;
mod home;
mod library;
mod links;
mod masters;
mod poe2;
mod poe2_links;
mod toolbar;
mod window;

use gpui::{ClipboardItem, Entity, Modifiers, TestAppContext, VisualTestContext};
use pob_core::Game;
use pob_fixtures::DesktopFixture;
use pob_session::AtlasSnapshot;
use rubigo::{MenuItem, SelectEvent};

use super::canvas::AtlasCanvasEvent;
use super::controller::AtlasController;
use super::workspace::AtlasWorkspace;
use crate::actions::CopyObject;
use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::home::atlas::AtlasHome;
use crate::rail::ToolId;
use crate::tabs::test_shell::{TestShell, open_atlas_test_shell};
use crate::tabs::test_support::{
    init_app, new_fixture, offline, open_app_window, write_atlas_data, write_both_games,
};
use crate::widgets::document_list::{EntryId, EntryKind};
use crate::{DesktopApp, SessionController, StartupBuild};

/// Nodes next to the start node: `2%` Maps found in Standard, `1%` in Ruthless.
pub(crate) const START_NEIGHBOR_A: u32 = 8132;
pub(crate) const START_NEIGHBOR_B: u32 = 10_884;
/// The `Outside Entities` choice node and its Mirror of Delirium effect.
pub(crate) const CHOICE_NODE: u32 = 712;
pub(crate) const DELIRIUM_EFFECT: u32 = 17_864;

/// Opens a shell with the Atlas trees in its game data.
pub(crate) fn open_atlas_shell<'a>(
    name: &str,
    cx: &'a mut TestAppContext,
) -> Option<TestShell<'a>> {
    open_atlas_test_shell(name, (1600., 1000.), cx)
}

/// A window of [`open_two_windows`]: its app, its session, and its test context.
pub(crate) type TestWindow = (
    Entity<DesktopApp>,
    Entity<SessionController>,
    VisualTestContext,
);

/// Sets up the app with the Atlas trees in its game data and opens two windows. The fixture
/// keeps the user folder until it drops.
pub(crate) fn open_two_windows(
    label: &str,
    cx: &mut TestAppContext,
) -> Option<(DesktopFixture, TestWindow, TestWindow)> {
    let fixture = new_fixture(label)?;
    let data_dir = write_both_games(&fixture);
    write_atlas_data(&data_dir);
    let _sessions = init_app(&fixture, data_dir, offline(), cx);
    let first = open_isolated_window(Game::Poe1, cx);
    let second = open_isolated_window(Game::Poe1, cx);
    Some((fixture, first, second))
}

/// Sets up the app with the Atlas trees in its game data and opens a window of `game`. The
/// fixture keeps the user folder until it drops.
pub(crate) fn open_game_window(
    label: &str,
    game: Game,
    cx: &mut TestAppContext,
) -> Option<(DesktopFixture, TestWindow)> {
    let fixture = new_fixture(label)?;
    let data_dir = write_both_games(&fixture);
    write_atlas_data(&data_dir);
    let _sessions = init_app(&fixture, data_dir, offline(), cx);
    let window = open_isolated_window(game, cx);
    Some((fixture, window))
}

/// Opens another window of `game` with its own test context.
fn open_isolated_window(game: Game, cx: &mut TestAppContext) -> TestWindow {
    let (app, session, visual) = open_app_window(game, StartupBuild::New, cx);
    let handle = visual.update(|window, _| window.window_handle());
    (app, session, VisualTestContext::from_window(handle, cx))
}

/// The list row of the folder or atlas tree at `path`.
pub(crate) fn row(kind: EntryKind, path: &str) -> EntryId {
    EntryId {
        kind,
        path: path.to_owned(),
    }
}

/// Lets the background work end and draws a frame.
pub(crate) fn settle(visual: &mut VisualTestContext) {
    visual.run_until_parked();
    let _ = visual.refresh();
    visual.run_until_parked();
}

/// Clicks the element `selector`.
pub(crate) fn click(visual: &mut VisualTestContext, selector: &'static str) {
    let _ = visual.refresh();
    let bounds = visual.debug_bounds(selector);
    assert!(bounds.is_some(), "{selector} must render");
    if let Some(bounds) = bounds {
        visual.simulate_click(bounds.center(), Modifiers::default());
    }
    settle(visual);
}

/// The entries of the atlas toolbar `"..."` menu.
pub(crate) fn more_menu(
    workspace: &Entity<AtlasWorkspace>,
    visual: &mut VisualTestContext,
) -> Vec<MenuItem> {
    workspace.update(visual, |w, cx| w.more_menu_items(cx))
}

/// Runs `label` from the atlas toolbar `"..."` menu and settles.
pub(crate) fn run_more_menu(
    workspace: &Entity<AtlasWorkspace>,
    label: &str,
    visual: &mut VisualTestContext,
) {
    let menu = more_menu(workspace, visual);
    let ran = crate::widgets::context_menu::test_support::run(&menu, label, visual);
    assert!(ran.is_ok(), "more menu {label}: {ran:?}");
    settle(visual);
}

/// Switches to the loadout at `index` through the toolbar loadout select.
pub(crate) fn select_loadout(
    workspace: &Entity<AtlasWorkspace>,
    index: usize,
    visual: &mut VisualTestContext,
) {
    let select = workspace.read_with(visual, |w, _| w.loadout_select.clone());
    select.update(visual, |_, cx| cx.emit(SelectEvent::Change(index)));
    settle(visual);
}

/// The atlas controller and window of `app`.
pub(crate) fn atlas_parts(
    app: &Entity<DesktopApp>,
    visual: &VisualTestContext,
) -> (Entity<AtlasController>, Entity<AtlasWorkspace>) {
    app.read_with(visual, |app, _| {
        (
            app.atlas_controller().clone(),
            app.atlas_workspace().clone(),
        )
    })
}

/// The snapshot of the open atlas tree.
pub(crate) fn snapshot(app: &Entity<DesktopApp>, visual: &VisualTestContext) -> AtlasSnapshot {
    let (controller, _) = atlas_parts(app, visual);
    let snapshot = controller.read_with(visual, |controller, _| controller.snapshot().cloned());
    assert!(snapshot.is_some(), "an atlas tree is open");
    snapshot.unwrap_or_else(|| unreachable!("asserted above"))
}

/// Switches to the Atlas tool, which shows the atlas tree of the window.
pub(crate) fn show_atlas_tree(app: &Entity<DesktopApp>, visual: &mut VisualTestContext) {
    app.update_in(visual, |app, window, cx| {
        app.select_tool(ToolId::Atlas, window, cx);
    });
    settle(visual);
    assert!(app.read_with(visual, |app, _| !app.is_tool_home_open(ToolId::Atlas)));
    assert!(visual.debug_bounds("atlas-workspace").is_some());
}

/// Opens a shell with a new atlas tree, and returns it with the atlas tree window.
pub(crate) fn open_new_tree<'a>(
    name: &str,
    cx: &'a mut TestAppContext,
) -> Option<(TestShell<'a>, Entity<AtlasWorkspace>)> {
    let shell = open_atlas_shell(name, cx)?;
    show_atlas_tree(&shell.app, shell.cx);
    let (_, workspace) = atlas_parts(&shell.app, shell.cx);
    Some((shell, workspace))
}

/// Opens the Atlas home page and returns it.
pub(crate) fn open_home(
    app: &Entity<DesktopApp>,
    visual: &mut VisualTestContext,
) -> Entity<AtlasHome> {
    app.update_in(visual, |app, window, cx| {
        app.open_atlas_home(None, window, cx);
    });
    settle(visual);
    let home = app.read_with(visual, |app, _| app.atlas_home());
    assert!(home.is_some(), "the Atlas home page opens");
    home.unwrap_or_else(|| unreachable!("asserted above"))
}

/// Clicks node `id` on the canvas of the atlas tree window.
pub(crate) fn click_node(app: &Entity<DesktopApp>, visual: &mut VisualTestContext, id: u32) {
    let (_, workspace) = atlas_parts(app, visual);
    let canvas = workspace.read_with(visual, |workspace, _| workspace.canvas().cloned());
    assert!(canvas.is_some(), "the canvas loaded");
    if let Some(canvas) = canvas {
        canvas.update(visual, |_, cx| cx.emit(AtlasCanvasEvent::NodeClicked(id)));
    }
    settle(visual);
}

/// Saves the open atlas tree as `path` through the controller.
pub(crate) fn save_atlas_as(app: &Entity<DesktopApp>, visual: &mut VisualTestContext, path: &str) {
    let (controller, _) = atlas_parts(app, visual);
    let path = path.to_owned();
    controller.update(visual, |controller, cx| {
        controller.save_as(
            controller.game(),
            path,
            |result, _| assert!(result.is_ok(), "{result:?}"),
            cx,
        );
    });
    settle(visual);
}

/// Writes `text` to the clipboard and simulates `Cmd/Ctrl+V`.
pub(crate) fn paste_clipboard_key(text: &str, visual: &mut VisualTestContext) {
    let key = if cfg!(target_os = "macos") {
        "cmd-v"
    } else {
        "ctrl-v"
    };
    visual.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
    visual.simulate_keystrokes(key);
    settle(visual);
}

/// Reads the plain text currently on the clipboard.
pub(crate) fn clipboard_text(visual: &VisualTestContext) -> Option<String> {
    visual.read_from_clipboard().and_then(|item| item.text())
}

/// Clears the clipboard, dispatches `Mod+C`, and asserts that `expected` was copied.
pub(crate) fn assert_mod_c_copies(expected: &str, visual: &mut VisualTestContext) {
    visual.write_to_clipboard(ClipboardItem::new_string(String::new()));
    visual.dispatch_action(CopyObject);
    settle(visual);
    assert_eq!(clipboard_text(visual).as_deref(), Some(expected));
}

/// Verifies `Mod+C` leaves the clipboard alone while `hovered_node` is under the pointer.
pub(crate) fn assert_hover_skips_copy(
    workspace: &Entity<AtlasWorkspace>,
    hovered_node: u32,
    visual: &mut VisualTestContext,
) {
    if let Some(canvas) = workspace.read_with(visual, |w, _| w.canvas().cloned()) {
        canvas.update(visual, |c, cx| {
            c.set_hovered_node_for_test(Some(hovered_node), cx);
        });
        visual.write_to_clipboard(ClipboardItem::new_string("kept".to_owned()));
        visual.dispatch_action(CopyObject);
        settle(visual);
        assert_eq!(clipboard_text(visual).as_deref(), Some("kept"));
        canvas.update(visual, |c, cx| c.set_hovered_node_for_test(None, cx));
    }
}

/// Verifies the unsaved-changes prompt is open with `expected` dirty documents.
pub(crate) fn assert_dirty_guard(
    app: &Entity<DesktopApp>,
    expected: &[DirtyDocument],
    visual: &VisualTestContext,
) {
    assert!(app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    assert_eq!(
        app.read_with(visual, DesktopApp::pending_guard_dirty_documents),
        expected
    );
}

/// Discards the open unsaved-changes guard and waits for its follow-up action.
pub(crate) fn discard_guard(app: &Entity<DesktopApp>, visual: &mut VisualTestContext) {
    app.update_in(visual, |app, window, cx| {
        app.discard_pending_guard(window, cx);
    });
    settle(visual);
}

/// Switches the window to `game`, which never asks.
pub(crate) fn switch_game(app: &Entity<DesktopApp>, game: Game, visual: &mut VisualTestContext) {
    app.update(visual, |app, cx| app.request_switch_game(game, cx));
    settle(visual);
    assert!(!app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    let session = app.read_with(visual, |app, _| app.session().clone());
    assert_eq!(active_game(&session, visual), game);
}

/// Changes the notes of the shown build to `notes`, which makes it dirty.
pub(crate) fn edit_notes(
    session: &Entity<SessionController>,
    notes: &'static str,
    visual: &mut VisualTestContext,
) {
    session.update(visual, |session, cx| {
        session.run_edit(|session| session.update_notes(notes.to_owned()), cx);
    });
    settle(visual);
    assert!(session.read_with(visual, |session, _| session.is_dirty()));
}

/// Current active game of the window session.
pub(crate) fn active_game(session: &Entity<SessionController>, visual: &VisualTestContext) -> Game {
    session.read_with(visual, |s, _| s.active_game())
}
