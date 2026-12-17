//! GPUI interaction tests of the trees of the Compare tab: the header, the overlay of the
//! compared build, the side-by-side trees, the copies of the compared tree, and the edits of the
//! compared build.

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, point, px};
use pob_core::Game;

use super::{Opened, TestResult, allocated, open_rich, settle};
use crate::sidebar::SidebarEvent;
use crate::tabs::TabId;
use crate::tabs::compare::{CompareSubView, CompareTab};
use crate::tabs::tree::TreeTab;
use crate::tabs::tree::role::TreeRole;

/// A compared build that allocates the notable `Brute` (node 2).
const RIVAL_XML: &str = "<PathOfBuilding><Build level=\"42\" className=\"Marauder\"/>\
    <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,2\"/></Tree></PathOfBuilding>";

fn compare_tab(opened: &Opened<'_>) -> Entity<CompareTab> {
    opened
        .app
        .read_with(opened.cx, |app, _| app.compare_tab().clone())
}

/// Adds `RIVAL_XML` to the Compare tab and shows its Tree view.
fn open_compare_tree(opened: &mut Opened<'_>) {
    let sidebar = opened
        .app
        .read_with(opened.cx, |app, _| app.sidebar().clone());
    sidebar.update(opened.cx, |_, cx| {
        cx.emit(SidebarEvent::SelectTab(TabId::Compare));
    });
    settle(opened.cx);
    let compare = compare_tab(opened);
    let model = compare.read_with(opened.cx, |tab, _| tab.model().clone());
    model.update(opened.cx, |model, cx| {
        model.run(|wb| wb.add_compared_build(RIVAL_XML, "Rival"), cx);
    });
    compare.update(opened.cx, |tab, cx| tab.show(CompareSubView::Tree, cx));
    settle(opened.cx);
}

fn trees(opened: &mut Opened<'_>) -> Vec<Entity<TreeTab>> {
    let compare = compare_tab(opened);
    opened.cx.update(|_, cx| compare.read(cx).shown_trees(cx))
}

fn click(opened: &mut Opened<'_>, selector: &'static str) -> TestResult {
    let bounds = opened
        .cx
        .debug_bounds(selector)
        .ok_or("the control is visible")?;
    opened.cx.simulate_click(bounds.center(), Modifiers::none());
    settle(opened.cx);
    Ok(())
}

fn spec_titles(opened: &Opened<'_>) -> (Vec<String>, Option<u32>) {
    opened.store.read_with(opened.cx, |store, _| {
        store.build().map_or_default(|build| {
            let titles = build.sets.tree_specs.iter().map(|s| s.title.clone());
            (titles.collect(), Some(build.sets.active_spec))
        })
    })
}

#[gpui::test]
fn the_overlay_marks_the_compared_build_and_the_trees_have_only_the_search(
    cx: &mut TestAppContext,
) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        open_compare_tree(&mut opened);

        let shown = trees(&mut opened);
        assert_eq!(shown.len(), 1, "the overlay shows one tree");
        let (overlay, added) = shown[0].read_with(opened.cx, |tree, _| {
            let marks = tree
                .tree
                .as_ref()
                .map(|t| t.build.marks.spec_compare.clone());
            (
                matches!(tree.role, TreeRole::Compare { overlay: true, .. }),
                marks
                    .flatten()
                    .is_some_and(|marks| marks.added.contains(&2)),
            )
        });
        assert!(
            overlay && added,
            "the tree marks the node of the compared build"
        );
        let bounds = |selector| opened.cx.debug_bounds(selector).map(|b| b.origin);
        let order = [
            "compare-tree-primary-spec",
            "compare-tree-primary-version",
            "compare-tree-compared-spec",
            "compare-tree-compared-version",
        ]
        .map(bounds);
        assert!(
            order.windows(2).all(|pair| match pair {
                [Some(left), Some(right)] => left.x < right.x && (left.y - right.y).abs() < px(2.),
                _ => false,
            }),
            "each tree version follows its tree set, the active build first: {order:?}"
        );
        let overlay = opened.cx.debug_bounds("compare-tree-overlay");
        assert!(
            overlay
                .zip(order[0])
                .is_some_and(|(row, spec)| row.origin.y > spec.y),
            "Overlay comparison is on a row of its own"
        );
        assert!(
            opened.cx.debug_bounds("tree-timeless-finder-btn").is_none(),
            "a tree of the Compare tab has the search only"
        );

        click(&mut opened, "compare-tree-overlay")?;
        let shown = trees(&mut opened);
        assert_eq!(shown.len(), 2, "both trees show side by side");
        let roles = shown
            .iter()
            .map(|tree| {
                tree.read_with(opened.cx, |tree, _| match &tree.role {
                    TreeRole::Compare { overlay, .. } => (true, *overlay),
                    TreeRole::Compared(_) => (false, false),
                    TreeRole::Tab => (true, true),
                })
            })
            .collect::<Vec<_>>();
        assert_eq!(roles, [(true, false), (false, false)]);
        let marks = shown[0].read_with(opened.cx, |tree, _| {
            tree.tree
                .as_ref()
                .map(|t| t.build.marks.spec_compare.clone())
        });
        assert_eq!(marks, Some(None), "the active tree drops the marks");
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn copies_the_compared_tree_and_uses_the_copy(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        open_compare_tree(&mut opened);
        let (before, active) = spec_titles(&opened);

        click(&mut opened, "compare-copy-tree")?;
        let (titles, now_active) = spec_titles(&opened);
        assert_eq!(titles.len(), before.len() + 1);
        assert!(titles.last().is_some_and(|t| t.ends_with("(Compared)")));
        assert_eq!(now_active, active, "Copy tree keeps the active spec");

        click(&mut opened, "compare-copy-and-use")?;
        let (titles, now_active) = spec_titles(&opened);
        assert_eq!(titles.len(), before.len() + 2);
        assert_eq!(now_active, u32::try_from(titles.len()).ok());
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn a_click_on_the_compared_tree_edits_only_the_compared_build(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        open_compare_tree(&mut opened);
        click(&mut opened, "compare-tree-overlay")?;
        let before = allocated(&opened);
        let compared = trees(&mut opened).pop().ok_or("no compared tree")?;
        let at = compared.read_with(opened.cx, |tab, _| {
            let tree = tab.tree.as_ref().ok_or("the compared tree shows")?;
            let node = tree.build.graph.node(2).ok_or("no node")?;
            let at = tab.view.camera().ok_or("no camera")?.project(node.position);
            #[expect(clippy::cast_possible_truncation, reason = "test view pixels")]
            let at = point(px(at.x as f32), px(at.y as f32));
            Ok::<_, &str>(tab.pointer.origin + at)
        })?;
        opened
            .cx
            .simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        opened
            .cx
            .simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        settle(opened.cx);

        let model = compare_tab(&opened).read_with(opened.cx, |tab, _| tab.model().clone());
        let compared_nodes = model.read_with(opened.cx, |model, _| {
            model.compared().map(|b| b.allocated_nodes.clone())
        });
        assert_eq!(compared_nodes, Some(vec![1]), "the click unallocates Brute");
        assert_eq!(
            allocated(&opened),
            before,
            "the active build keeps its nodes"
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
