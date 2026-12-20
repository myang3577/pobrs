//! GPUI tests of the Atlas tool on the committed 3.30 Atlas trees: the Atlas home page, the atlas
//! tree window, and the shell parts (guard, title, Save As, `PoE` 2 empty state).

mod home;
mod links;
mod window;

use gpui::{Entity, Modifiers, VisualTestContext};
use pob_session::AtlasSnapshot;

use super::canvas::AtlasCanvasEvent;
use super::controller::AtlasController;
use super::workspace::AtlasWorkspace;
use crate::DesktopApp;
use crate::home::atlas::AtlasHome;
use crate::rail::ToolId;
use crate::tabs::test_shell::{TestShell, open_atlas_test_shell};

/// Nodes next to the start node: `2%` Maps found in Standard, `1%` in Ruthless.
pub(crate) const START_NEIGHBOR_A: u32 = 8132;
pub(crate) const START_NEIGHBOR_B: u32 = 10_884;
/// The `Outside Entities` choice node and its Mirror of Delirium effect.
pub(crate) const CHOICE_NODE: u32 = 712;
pub(crate) const DELIRIUM_EFFECT: u32 = 17_864;

/// Opens a shell with the Atlas trees in its game data.
pub(crate) fn open_atlas_shell<'a>(
    name: &str,
    cx: &'a mut gpui::TestAppContext,
) -> Option<TestShell<'a>> {
    open_atlas_test_shell(name, (1600., 1000.), cx)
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

/// Switches to the Atlas tool and starts a new atlas tree from its home page.
pub(crate) fn start_atlas_tree(app: &Entity<DesktopApp>, visual: &mut VisualTestContext) {
    app.update_in(visual, |app, window, cx| {
        app.select_tool(ToolId::Atlas, window, cx);
    });
    settle(visual);
    click(visual, "atlas-new");
    settle(visual);
    assert!(app.read_with(visual, |app, cx| !app.is_tool_home_open(ToolId::Atlas, cx)));
}

/// Opens a shell with a new atlas tree, and returns it with the atlas tree window.
pub(crate) fn open_new_tree<'a>(
    name: &str,
    cx: &'a mut gpui::TestAppContext,
) -> Option<(TestShell<'a>, Entity<AtlasWorkspace>)> {
    let shell = open_atlas_shell(name, cx)?;
    start_atlas_tree(&shell.app, shell.cx);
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
        controller.save_as(path, |result, _| assert!(result.is_ok(), "{result:?}"), cx);
    });
    settle(visual);
}
