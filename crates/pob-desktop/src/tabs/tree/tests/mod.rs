//! Shared fixtures and helpers for passive tree GPUI tests.

mod camera;
mod canvas;
mod center_ascendancy;
mod choice_popup;
mod ctrl_click;
mod interactions;
mod menu;
mod panel;
mod power_report;
mod shortcuts;
mod timeless;
mod tools;
mod tooltip_lock;

use std::path::Path;

use gpui::{
    AppContext, Entity, Modifiers, MouseButton, Pixels, Point as GpuiPoint, TestAppContext,
    VisualTestContext, point, px,
};
use pob_build::SetKind;
use pob_core::Game;
use pob_data_gen::tree::PassiveTreeData;
use pob_fixtures::{DesktopFixture, desktop_game_data, desktop_tree};
use pob_session::{SessionKind, Sessions};
use pob_tree_model::camera::Camera;
use serde_json::json;

use super::TreeTab;
use crate::app::DesktopApp;
use crate::app::Documents;
use crate::session::{SessionController, StartupBuild};
use crate::tabs::test_support::{free_after_test, open_app_window};

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A Tree tab in the desktop shell, as the app shows it.
pub(in crate::tabs) struct Opened<'a> {
    pub(in crate::tabs) app: Entity<DesktopApp>,
    pub(super) tab: Entity<TreeTab>,
    pub(in crate::tabs) session: Entity<SessionController>,
    pub(in crate::tabs) cx: &'a mut VisualTestContext,
    _fixture: DesktopFixture,
}

/// Sessions that keep their builds and settings in `fixture`.
fn fixture_sessions(fixture: &DesktopFixture) -> Sessions {
    Sessions::new(fixture.root(), pob_session::assets::AssetStore::default())
}

pub(super) fn make_session(
    fixture: &DesktopFixture,
    data: &Path,
    games: &[Game],
    initial: Game,
    cx: &mut TestAppContext,
) -> Result<Entity<SessionController>, Box<dyn std::error::Error>> {
    let sessions = fixture_sessions(fixture);
    sessions.load_game_data(&Ok(data.to_path_buf()));
    let (_, session) = sessions.open(SessionKind::Window, Game::Poe1);
    assert_eq!(session.status()?.session_status.loaded_games, games);
    if initial == Game::Poe1 {
        session.new_build(initial)?;
    } else {
        session.switch_game(initial)?;
    }
    Ok(cx.new(|_| SessionController::from_session(session)))
}

/// Presses and releases `key`, as a real key press does, and draws the result.
pub(super) fn press(cx: &mut VisualTestContext, key: &'static str) {
    crate::tabs::test_keys::press(cx, key);
    settle(cx);
}

pub(super) fn settle(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

pub(super) fn focus_tab(opened: &mut Opened<'_>) {
    let tab = opened.tab.clone();
    opened.cx.update(|window, cx| {
        let handle = tab.read(cx).focus_handle.clone();
        window.focus(&handle, cx);
    });
}

pub(super) fn open(cx: &mut TestAppContext) -> Result<Opened<'_>, Box<dyn std::error::Error>> {
    let fixture = DesktopFixture::new("tree_tab")?;
    let data = fixture.write_game_data(Game::Poe1, "data")?;
    open_shell(fixture, &data, &[Game::Poe1], Game::Poe1, cx)
}

/// Opens the desktop shell on the Tree tab with the focus on the shell root, as at startup.
pub(super) fn open_shell<'a>(
    fixture: DesktopFixture,
    data: &Path,
    games: &[Game],
    initial: Game,
    cx: &'a mut TestAppContext,
) -> Result<Opened<'a>, Box<dyn std::error::Error>> {
    init_shell(cx)?;
    let session = make_session(&fixture, data, games, initial, cx)?;
    Ok(open_window(fixture, session, cx))
}

fn init_shell(cx: &mut TestAppContext) -> Result<(), Box<dyn std::error::Error>> {
    cx.update(rubigo::init)?;
    cx.update(crate::actions::bind_keys);
    Ok(())
}

/// Opens the desktop shell window on `session`.
fn open_window(
    fixture: DesktopFixture,
    session: Entity<SessionController>,
    cx: &mut TestAppContext,
) -> Opened<'_> {
    let documents = cx.update(|cx| Documents::new(session.clone(), cx));
    let (app, visual) =
        cx.add_window_view(move |window, cx| DesktopApp::new(documents, window, cx));
    visual.update(|window, _| window.activate_window());
    settle(visual);
    free_after_test(visual);
    let tab = app.read_with(visual, |app, _| app.tree_tab().clone());
    Opened {
        app,
        tab,
        session,
        cx: visual,
        _fixture: fixture,
    }
}

pub(super) fn rich_tree(game: Game) -> Result<PassiveTreeData, Box<dyn std::error::Error>> {
    let mut raw = serde_json::to_value(desktop_tree(game)?)?;
    raw["classes"] = match game {
        Game::Poe1 => json!([
            {"id": 1, "name": "Marauder", "base_str": 20, "base_dex": 10, "base_int": 10, "start_node": 1,
             "ascendancies": [{"id": "Juggernaut", "name": "Juggernaut"}]},
            {"id": 2, "name": "Ranger", "base_str": 10, "base_dex": 20, "base_int": 10, "start_node": 9,
             "ascendancies": [{"id": "Deadeye", "name": "Deadeye"}]}
        ]),
        Game::Poe2 => json!([
            {"id": 6, "name": "Warrior", "base_str": 20, "base_dex": 10, "base_int": 10, "start_node": 1,
             "ascendancies": [{"id": "Titan", "name": "Titan"}]},
            {"id": 2, "name": "Ranger", "base_str": 10, "base_dex": 20, "base_int": 10, "start_node": 9,
             "ascendancies": [{"id": "Deadeye", "name": "Deadeye"}]}
        ]),
    };
    raw["mastery_effects"] = json!({
        "101": ["+50 to maximum Life"],
        "102": ["+30 to Strength"]
    });
    if game == Game::Poe2 {
        raw["attribute_options"] = json!([
            {"name": "Strength", "stats": ["+5 to Strength"], "unlocked_by": []},
            {"name": "Dexterity", "stats": ["+5 to Dexterity"], "unlocked_by": []},
            {"name": "Intelligence", "stats": ["+5 to Intelligence"], "unlocked_by": []}
        ]);
    }
    raw["groups"] = json!([
        {"id": 7, "x": 0.0, "y": 0.0, "orbits": [0, 1, 2, 3], "nodes": [1, 2, 3, 4, 5, 6, 9]}
    ]);
    raw["nodes"] = json!([
        {"id": 1, "name": "Start", "kind": "class_start", "group_id": 7, "orbit": 0, "orbit_index": 0,
         "out_edges": [2, 4], "in_edges": [], "stats": [], "mastery_effect_ids": [], "unlock_nodes": [],
         "free_allocate": false, "grant_passive_points": 0},
        {"id": 2, "name": "Brute", "kind": "notable", "group_id": 7, "orbit": 1, "orbit_index": 0,
         "out_edges": [3, 5, 6], "in_edges": [1], "stats": ["+20 to Strength", "+30 to maximum Life"],
         "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "grant_passive_points": 0},
        {"id": 3, "name": "Heart of Oak", "kind": "notable", "group_id": 7, "orbit": 2, "orbit_index": 0,
         "out_edges": [], "in_edges": [2, 4], "stats": ["+40 to maximum Life"],
         "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "grant_passive_points": 0},
        {"id": 4, "name": "Attribute", "kind": "normal", "group_id": 7, "orbit": 1, "orbit_index": 2,
         "out_edges": [3], "in_edges": [1], "stats": ["+5 to any Attribute"],
         "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "grant_passive_points": 0},
        {"id": 5, "name": "Jewel Socket", "kind": "jewel_socket", "group_id": 7, "orbit": 2, "orbit_index": 3,
         "out_edges": [], "in_edges": [2], "stats": [],
         "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "grant_passive_points": 0},
        {"id": 6, "name": "Life Mastery", "kind": "mastery", "group_id": 7, "orbit": 2, "orbit_index": 6,
         "out_edges": [], "in_edges": [2], "stats": [],
         "mastery_effect_ids": [101, 102], "unlock_nodes": [], "free_allocate": false, "grant_passive_points": 0},
        {"id": 9, "name": "Ranger Start", "kind": "class_start", "group_id": 7, "orbit": 3, "orbit_index": 6,
         "out_edges": [], "in_edges": [], "stats": [],
         "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "grant_passive_points": 0}
    ]);
    Ok(serde_json::from_value(raw)?)
}

pub(in crate::tabs) fn open_rich(
    game: Game,
    cx: &mut TestAppContext,
) -> Result<Opened<'_>, Box<dyn std::error::Error>> {
    let fixture = DesktopFixture::new("tree_tools")?;
    let data =
        fixture.write_game_data_with_tree("data", &rich_tree(game)?, &desktop_game_data(game)?)?;
    open_shell(fixture, &data, &[game], game, cx)
}

/// Opens the desktop shell on a build whose tree is of the version before the current one.
pub(super) fn open_older_tree(
    cx: &mut TestAppContext,
) -> Result<Opened<'_>, Box<dyn std::error::Error>> {
    const XML: &str = "<PathOfBuilding>\
         <Build targetVersion=\"3_0\" level=\"90\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"3_29\" classId=\"1\" nodes=\"1,2\"/></Tree>\
         </PathOfBuilding>";
    let game = Game::Poe1;
    let fixture = DesktopFixture::new("tree_older")?;
    let mut tree = rich_tree(game)?;
    let bundle = desktop_game_data(game)?;
    let data = fixture.write_game_data_with_tree("data", &tree, &bundle)?;
    tree.tree_version = "3_29".to_owned();
    let _ = fixture.write_game_data_with_tree("data", &tree, &bundle)?;
    init_shell(cx)?;
    let session = make_session(&fixture, &data, &[game], game, cx)?;
    let opened = open_window(fixture, session, cx);
    opened.session.update(opened.cx, |session, cx| {
        session.import_build(XML.to_owned(), None, cx);
    });
    settle(opened.cx);
    Ok(opened)
}

/// Opens the desktop shell as the app starts: the session restores the game data on the background
/// executor, and the shell then opens its startup tab.
pub(super) fn open_rich_after_startup(
    game: Game,
    cx: &mut TestAppContext,
) -> Result<Opened<'_>, Box<dyn std::error::Error>> {
    let fixture = DesktopFixture::new("tree_startup")?;
    let data =
        fixture.write_game_data_with_tree("data", &rich_tree(game)?, &desktop_game_data(game)?)?;
    init_shell(cx)?;
    let sessions = fixture_sessions(&fixture);
    let location = pob_session::settings::LocationFile::new(fixture.root());
    let sites = crate::tabs::test_support::offline();
    cx.update(|cx| crate::windows::init(sessions, Ok(data), location, sites, cx));
    let (app, session, visual) = open_app_window(Game::Poe1, StartupBuild::LastBuild, cx);
    settle(visual);
    let tab = app.read_with(visual, |app, _| app.tree_tab().clone());
    Ok(Opened {
        app,
        tab,
        session,
        cx: visual,
        _fixture: fixture,
    })
}

/// Allocates `path` (ending in a socket), adds `raw` to the build, and sockets it into the last
/// node of `path`. Returns the added item's ID.
pub(in crate::tabs) fn socket_jewel(
    opened: &mut Opened<'_>,
    path: &'static [u32],
    raw: &'static str,
) -> Result<u32, &'static str> {
    let node_id = *path.last().ok_or("empty socket path")?;
    opened.session.update(opened.cx, |session, cx| {
        session.run_edit(move |session| session.allocate_passive_nodes(path, 0), cx);
        session.run_edit(move |session| session.add_item(raw), cx);
    });
    settle(opened.cx);
    let item_id = opened
        .session
        .read_with(opened.cx, |session, _| {
            session
                .build()
                .and_then(|b| b.all_items.first().map(|item| item.id))
        })
        .ok_or("the build has no jewel")?;
    opened.session.update(opened.cx, |session, cx| {
        let choice = pob_session::edit::tree_choices::TreeChoice::Jewel {
            node_id,
            item_id: Some(item_id),
        };
        session.make_tree_choice(choice, cx);
    });
    settle(opened.cx);
    Ok(item_id)
}

pub(super) fn camera(opened: &Opened<'_>) -> Result<Camera, &'static str> {
    opened
        .tab
        .read_with(opened.cx, |tab, _| tab.view.camera())
        .ok_or("the tab shows no tree")
}

/// The window position of node `id`.
pub(super) fn node_position(
    opened: &Opened<'_>,
    id: u32,
) -> Result<GpuiPoint<Pixels>, &'static str> {
    opened.tab.read_with(opened.cx, |tab, _| {
        let tree = tab.tree.as_ref().ok_or("the tab shows no tree")?;
        let node = tree.build.graph.node(id).ok_or("no node")?;
        let at = tab.view.camera().ok_or("no camera")?.project(node.position);
        #[expect(clippy::cast_possible_truncation, reason = "test view pixels")]
        let at = point(px(at.x as f32), px(at.y as f32));
        Ok(tab.pointer.origin + at)
    })
}

pub(super) fn allocated(opened: &Opened<'_>) -> Vec<u32> {
    opened.session.read_with(opened.cx, |session, _| {
        session
            .build()
            .map_or_else(Vec::new, |build| build.allocated_nodes.clone())
    })
}

/// The nodes of weapon set `index` (0 for weapon set 1).
pub(super) fn weapon_set_nodes(opened: &Opened<'_>, index: usize) -> Vec<u32> {
    opened.session.read_with(opened.cx, |session, _| {
        session
            .build()
            .map_or_else(Vec::new, |b| b.weapon_set_nodes[index].clone())
    })
}

/// Adds the passive tree `Bossing` and makes it the active one.
pub(super) fn add_bossing_spec(opened: &mut Opened<'_>) {
    opened.session.update(opened.cx, |session, cx| {
        session.run_edit(
            |session| session.create_set(SetKind::TreeSpec, Some("Bossing".to_owned()), true),
            cx,
        );
    });
    settle(opened.cx);
}

/// Turns the node power on or off, as its button does.
pub(super) fn show_power(opened: &mut Opened<'_>, shown: bool) {
    opened
        .tab
        .update(opened.cx, |tab, cx| tab.set_power_shown(shown, cx));
}

pub(super) fn active_spec(opened: &Opened<'_>) -> Option<u32> {
    opened.session.read_with(opened.cx, |session, _| {
        session.build().map(|b| b.sets.active_spec)
    })
}

pub(super) fn click_node(
    opened: &mut Opened<'_>,
    id: u32,
    button: MouseButton,
    mods: Modifiers,
) -> Result<(), &'static str> {
    let at = node_position(opened, id)?;
    opened.cx.simulate_mouse_down(at, button, mods);
    opened.cx.simulate_mouse_up(at, button, mods);
    settle(opened.cx);
    Ok(())
}

pub(super) fn hover_node(opened: &mut Opened<'_>, id: u32) -> Result<(), &'static str> {
    let at = node_position(opened, id)?;
    opened.cx.simulate_mouse_move(at, None, Modifiers::none());
    settle(opened.cx);
    Ok(())
}

/// Chooses the allocation mode `mode` (`0` = Both/All, `1..=3` = Set 1..3), as its button does.
pub(super) fn select_alloc_mode(opened: &mut Opened<'_>, mode: u32) {
    opened
        .tab
        .update(opened.cx, |tab, cx| tab.on_alloc_mode_selected(mode, cx));
}

/// Clicks the control `selector`.
pub(super) fn click_control(
    opened: &mut Opened<'_>,
    selector: &'static str,
) -> Result<(), Box<dyn std::error::Error>> {
    let bounds = opened
        .cx
        .debug_bounds(selector)
        .ok_or_else(|| format!("{selector} does not show"))?;
    opened.cx.simulate_click(bounds.center(), Modifiers::none());
    settle(opened.cx);
    Ok(())
}
