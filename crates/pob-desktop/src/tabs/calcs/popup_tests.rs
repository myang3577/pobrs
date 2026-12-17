//! The passive node preview of a breakdown follows the build.

use gpui::{AppContext, Bounds, Entity, TestAppContext};
use pob_app::BreakdownCellTooltip;
use pob_core::Game;
use pob_fixtures::DesktopFixture;
use pob_workbench::Workbench;
use pob_workbench::views::calcs_tab::NodePreview;

use super::BreakdownPopup;
use crate::widgets::breakdown::CellTooltipHover;
use crate::workbench::WorkbenchStore;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The `Brute` notable of the fixture tree.
const NODE: u32 = 2;

const BRUTE_XML: &str = r#"<PathOfBuilding><Build level="1" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1,2"/></Tree></PathOfBuilding>"#;

fn check(result: &TestResult) {
    assert!(result.is_ok(), "{result:?}");
}

fn hover_node(popup: &Entity<BreakdownPopup>, cx: &mut TestAppContext) {
    popup.update(cx, |popup, cx| {
        let hover = CellTooltipHover {
            tooltip: BreakdownCellTooltip::PassiveNode { node_id: NODE },
            bounds: Bounds::default(),
        };
        popup.set_hover(Some(hover), cx);
    });
    cx.run_until_parked();
}

fn shown(popup: &Entity<BreakdownPopup>, cx: &TestAppContext) -> Option<NodePreview> {
    popup.read_with(cx, |popup, cx| popup.current_preview(cx).cloned())
}

/// The preview of the build of `store`, made at once.
fn expected(
    store: &Entity<WorkbenchStore>,
    cx: &TestAppContext,
) -> Result<Option<NodePreview>, Box<dyn std::error::Error>> {
    store.read_with(cx, |store, _| {
        let build = store.build().ok_or("no build")?;
        Ok(store
            .workbench()
            .passive_node_preview(build.game, NODE, &build.allocated_nodes)?)
    })
}

/// A workbench with the `PoE` 1 fixture data and a build that allocates the `Brute` notable.
fn brute_workbench(fixture: &DesktopFixture) -> Result<Workbench, Box<dyn std::error::Error>> {
    let root = fixture.root();
    let workbench = Workbench::new(root.join("builds"), root.join("settings.json"));
    workbench.load_game_data(Game::Poe1, &fixture.write_game_data(Game::Poe1, "data")?)?;
    workbench.import_build(BRUTE_XML)?;
    Ok(workbench)
}

#[gpui::test]
fn a_new_build_shows_a_new_node_preview(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_node_preview")?;
        let workbench = brute_workbench(&fixture)?;
        let store = cx.new(|_| WorkbenchStore::from_workbench(workbench));
        let popup = cx.new(|cx| BreakdownPopup::new(store.clone(), cx));

        hover_node(&popup, cx);
        let allocated = expected(&store, cx)?;
        assert!(allocated.is_some(), "the tree has the node");
        assert_eq!(shown(&popup, cx), allocated);

        store.update(cx, |store, cx| store.new_build(Game::Poe1, cx));
        cx.run_until_parked();
        assert_eq!(shown(&popup, cx), None, "the old preview does not show");

        hover_node(&popup, cx);
        let unallocated = expected(&store, cx)?;
        assert_ne!(unallocated, allocated, "the new build has no Brute");
        assert_eq!(shown(&popup, cx), unallocated);
        Ok(())
    })());
}
