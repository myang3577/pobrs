//! Tests of the canvas on the committed `PoE` 2 Atlas, without art: the fit of one tree, the
//! nodes that a click reaches, and the area level and requirement lines of the tooltip.

use std::error::Error;
use std::sync::Arc;

use gpui::TestAppContext;
use pob_session::views::tree::nodes::NodeChoice;
use pob_tree_model::geometry::Point;

use super::{AtlasCanvasData, AtlasCanvasEvent, AtlasTreeCanvas, TestResult, data_of, show_data};

/// The start node of the main tree.
const CORE_START: u32 = 25_703;
/// The start node of the Breach sub-tree.
const BREACH_START: u32 = 5477;
/// A free node of the main tree (Greater Gifts), with a requirement and no area level.
const FREE_NODE: u32 = 1948;
/// A choice keystone of the main tree that applies to level 75 areas, with a requirement.
const LEVEL_75_CHOICE: u32 = 717;

fn poe2_data() -> Result<Arc<AtlasCanvasData>, Box<dyn Error>> {
    data_of("atlas-poe2-1_0.json")
}

#[gpui::test]
fn fit_tree_shows_one_tree_of_the_atlas(cx: &mut TestAppContext) {
    let result = check_fit_tree_shows_one_tree_of_the_atlas(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_fit_tree_shows_one_tree_of_the_atlas(cx: &mut TestAppContext) -> TestResult {
    let shown = show_data(cx, poe2_data()?)?;
    let whole = shown.camera()?;
    shown
        .canvas
        .update(shown.cx, |canvas, cx| canvas.fit_tree(BREACH_START, cx));
    let fitted = shown.camera()?;
    assert!(fitted.scale > whole.scale);
    let (size, breach, core) = shown.canvas.read_with(shown.cx, |canvas, _| {
        let graph = canvas.data.graph();
        let breach: Vec<Point> = graph.atlas_tree_positions(BREACH_START).collect();
        let core = graph.node(CORE_START).map(|node| node.position);
        (canvas.view.size, breach, core)
    });
    let inside = |at: Point| {
        let at = fitted.project(at);
        (0.0..=size.width).contains(&at.x) && (0.0..=size.height).contains(&at.y)
    };
    assert_eq!(breach.len(), 33);
    assert!(breach.into_iter().all(inside));
    assert!(!inside(core.ok_or("no core start")?));
    // A node that starts no tree keeps the camera.
    shown
        .canvas
        .update(shown.cx, |canvas, cx| canvas.fit_tree(FREE_NODE, cx));
    assert_eq!(shown.camera()?, fitted);
    shown.canvas.update(shown.cx, AtlasTreeCanvas::fit);
    assert_eq!(shown.camera()?, whole);
    Ok(())
}

#[gpui::test]
fn clicks_reach_free_nodes_but_not_start_nodes(cx: &mut TestAppContext) {
    let result = check_clicks_reach_free_nodes_but_not_start_nodes(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_clicks_reach_free_nodes_but_not_start_nodes(cx: &mut TestAppContext) -> TestResult {
    let mut shown = show_data(cx, poe2_data()?)?;
    shown
        .canvas
        .update(shown.cx, |canvas, cx| canvas.fit_tree(CORE_START, cx));
    shown.settle();
    shown.click(FREE_NODE)?;
    shown.click(CORE_START)?;
    assert_eq!(
        *shown.events.borrow(),
        [AtlasCanvasEvent::NodeClicked(FREE_NODE)]
    );
    Ok(())
}

#[test]
fn tooltips_list_the_area_level_and_the_requirement() -> TestResult {
    let data = poe2_data()?;
    let free = data.node_view(FREE_NODE, None).ok_or("no free node")?;
    assert_eq!(free.reminder_text, ["Requires entering a Moment of Zen."]);
    let lines = [
        "Applies to Level 75+ Areas",
        "Requires completing the Burning Monolith",
    ];
    let open = data
        .node_view(LEVEL_75_CHOICE, None)
        .ok_or("no choice node")?;
    assert_eq!(open.reminder_text, lines);
    // A chosen option keeps the lines of its node.
    let Some(NodeChoice::Variant { variants }) = &open.choice else {
        return Err("the node offers no options".into());
    };
    let option = variants.first().ok_or("no option")?;
    let chosen = data
        .node_view(LEVEL_75_CHOICE, Some(option.effect_id))
        .ok_or("no choice node")?;
    assert_eq!(chosen.choice, None);
    assert_eq!(chosen.reminder_text, lines);
    assert_eq!(data.node_view(BREACH_START, None), None);
    Ok(())
}

#[gpui::test]
fn chosen_option_icon_updates_the_canvas_build_marks(cx: &mut TestAppContext) {
    let result = check_chosen_option_icon_updates_the_canvas_build_marks(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_chosen_option_icon_updates_the_canvas_build_marks(cx: &mut TestAppContext) -> TestResult {
    const CHOSEN_PATH: u32 = 55_675;
    const STRONGBOX_EFFECT: u32 = 45_262;
    const SHRINES_EFFECT: u32 = 25_603;
    const STRONGBOX_ICON: &str = "Art/2DArt/SkillIcons/passives/AtlasTrees/StrongboxNotable1.dds";
    const SHRINES_ICON: &str = "Art/2DArt/SkillIcons/passives/AtlasTrees/ShrinesNode.dds";

    let shown = show_data(cx, poe2_data()?)?;
    shown.canvas.update(shown.cx, |canvas, cx| {
        canvas.set_marks(
            super::AtlasMarks {
                allocated: [CHOSEN_PATH].into_iter().collect(),
                choices: [(CHOSEN_PATH, STRONGBOX_EFFECT)].into_iter().collect(),
                ..super::AtlasMarks::default()
            },
            cx,
        );
    });
    let icon = shown.canvas.read_with(shown.cx, |canvas, _| {
        canvas.build.icon_overrides.get(&CHOSEN_PATH).cloned()
    });
    assert_eq!(icon.as_deref(), Some(STRONGBOX_ICON));

    // Switching the chosen option replaces the icon override; clearing removes it.
    shown.canvas.update(shown.cx, |canvas, cx| {
        canvas.set_marks(
            super::AtlasMarks {
                allocated: [CHOSEN_PATH].into_iter().collect(),
                choices: [(CHOSEN_PATH, SHRINES_EFFECT)].into_iter().collect(),
                ..super::AtlasMarks::default()
            },
            cx,
        );
    });
    let switched = shown.canvas.read_with(shown.cx, |canvas, _| {
        canvas.build.icon_overrides.get(&CHOSEN_PATH).cloned()
    });
    assert_eq!(switched.as_deref(), Some(SHRINES_ICON));

    shown.canvas.update(shown.cx, |canvas, cx| {
        canvas.set_marks(
            super::AtlasMarks {
                allocated: [CHOSEN_PATH].into_iter().collect(),
                ..super::AtlasMarks::default()
            },
            cx,
        );
    });
    let cleared = shown
        .canvas
        .read_with(shown.cx, |canvas, _| canvas.build.icon_overrides.is_empty());
    assert!(cleared);
    Ok(())
}
