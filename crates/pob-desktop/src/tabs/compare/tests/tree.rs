//! The Tree view of the Compare tab: the header of both builds, the overlay of the compared
//! build, the side-by-side trees with the search only, the copies of the compared tree, and the
//! edits and stat previews of the compared build.

use std::time::Duration;

use gpui::{Entity, Modifiers, MouseButton, Pixels, TestAppContext, point, px};
use pob_core::Game;
use pob_tree_model::camera::Camera;

use super::CompareTest;
use crate::TabId;
use crate::tabs::compare::CompareSubView;
use crate::tabs::tree::TreeTab;
use crate::tabs::tree::role::TreeRole;
use crate::tabs::tree::tests::{open_rich, socket_jewel};
use crate::widgets::context_menu::test_support::{labels, run};

/// A compared build that allocates the notable `Brute` (node 2).
const RIVAL_XML: &str = "<PathOfBuilding><Build targetVersion=\"3_0\" level=\"42\" className=\"Marauder\"/>\
    <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"1,2\"/></Tree></PathOfBuilding>";

const JEWEL: &str =
    "Rarity: UNIQUE\nWatcher's Eye\nPrismatic Jewel\n--------\n+5% to maximum Life\n";

/// The Compare tab of a new build with `RIVAL_XML` compared, on the Tree view.
fn open_tree<'a>(name: &str, cx: &'a mut TestAppContext) -> Option<CompareTest<'a>> {
    let mut test = CompareTest::open(name, None, cx)?;
    test.compare(RIVAL_XML, "Rival");
    test.show(CompareSubView::Tree);
    test.cx.run_until_parked();
    Some(test)
}

fn trees(test: &mut CompareTest<'_>) -> Vec<Entity<TreeTab>> {
    let tab = test.tab.clone();
    test.cx.update(|_, cx| tab.read(cx).shown_trees(cx))
}

/// The kind of each shown tree: whether it shows the active build, and with the overlay.
fn roles(test: &mut CompareTest<'_>) -> Vec<(bool, bool)> {
    trees(test)
        .iter()
        .map(|tree| {
            tree.read_with(test.cx, |tree, _| match &tree.role {
                TreeRole::Compare { overlay, .. } => (true, *overlay),
                TreeRole::Compared(_) => (false, false),
                TreeRole::Tab => (true, true),
            })
        })
        .collect()
}

fn spec_titles(test: &mut CompareTest<'_>) -> (Vec<String>, Option<u32>) {
    test.session.read_with(test.cx, |session, _| {
        session.build().map_or_default(|build| {
            let titles = build.sets.tree_specs.iter().map(|s| s.title.clone());
            (titles.collect(), Some(build.sets.active_spec))
        })
    })
}

#[gpui::test]
fn the_header_puts_each_tree_version_after_its_tree_set(cx: &mut TestAppContext) {
    let Some(mut test) = open_tree("compare_tree_header", cx) else {
        return;
    };
    let order = [
        "compare-tree-primary-spec",
        "compare-tree-primary-version",
        "compare-tree-compared-spec",
        "compare-tree-compared-version",
    ]
    .map(|selector| test.bounds(selector).map(|b| b.origin));
    assert!(
        order.windows(2).all(|pair| match pair {
            [Some(left), Some(right)] => left.x < right.x && (left.y - right.y).abs() < px(2.),
            _ => false,
        }),
        "each tree version follows its tree set, the active build first: {order:?}"
    );
    let overlay = test.bounds("compare-tree-overlay");
    assert!(
        overlay
            .zip(order[0])
            .is_some_and(|(row, spec)| row.origin.y > spec.y),
        "Overlay comparison is on a row of its own"
    );
}

#[gpui::test]
fn the_overlay_marks_the_compared_build_and_the_trees_have_only_the_search(
    cx: &mut TestAppContext,
) {
    let Some(mut test) = open_tree("compare_tree_overlay", cx) else {
        return;
    };
    assert_eq!(
        roles(&mut test),
        [(true, true)],
        "the overlay shows one tree"
    );
    let marks = |test: &mut CompareTest<'_>| {
        let tree = trees(test).swap_remove(0);
        tree.read_with(test.cx, |tree, _| {
            tree.tree
                .as_ref()
                .and_then(|t| t.build.marks.spec_compare.clone())
        })
    };
    assert!(
        marks(&mut test).is_some_and(|marks| marks.added.contains(&2)),
        "the tree marks the node of the compared build"
    );
    assert!(
        !test.shows("tree-timeless-finder-btn"),
        "a tree of the Compare tab has the search only"
    );

    test.click("compare-tree-overlay");
    assert_eq!(roles(&mut test), [(true, false), (false, false)]);
    assert!(
        marks(&mut test).is_none(),
        "the active tree drops the marks"
    );
}

#[gpui::test]
fn copies_the_compared_tree_and_uses_the_copy(cx: &mut TestAppContext) {
    let Some(mut test) = open_tree("compare_tree_copy", cx) else {
        return;
    };
    let (before, active) = spec_titles(&mut test);

    test.click("compare-copy-tree");
    let (titles, now_active) = spec_titles(&mut test);
    assert_eq!(titles.len(), before.len() + 1);
    assert!(titles.last().is_some_and(|t| t.ends_with("(Compared)")));
    assert_eq!(now_active, active, "Copy tree keeps the active spec");

    test.click("compare-copy-and-use");
    let (titles, now_active) = spec_titles(&mut test);
    assert_eq!(titles.len(), before.len() + 2);
    assert_eq!(now_active, u32::try_from(titles.len()).ok());
}

#[gpui::test]
fn the_menu_of_a_node_of_the_compared_tree_copies_the_tree(cx: &mut TestAppContext) {
    let Some(mut test) = open_tree("compare_tree_menu", cx) else {
        return;
    };
    test.click("compare-tree-overlay");
    let (before, _) = spec_titles(&mut test);
    let compared = trees(&mut test).pop();
    assert!(
        compared.is_some(),
        "the Compare tab shows the compared tree"
    );
    let Some(compared) = compared else {
        return;
    };
    let items = compared.update(test.cx, |tab, cx| {
        tab.node_menu(2, point(px(0.), px(0.)), cx)
    });
    assert_eq!(
        labels(&items),
        [
            "Unallocate",
            "|",
            "Copy tree to my build",
            "Copy tree and use",
            "|",
            "Copy name",
            "|",
            "Open wiki page"
        ]
    );
    let ran = run(&items, "Copy tree to my build", test.cx);
    assert!(ran.is_ok(), "{ran:?}");
    assert_eq!(spec_titles(&mut test).0.len(), before.len() + 1);
}

#[gpui::test]
fn edit_jewel_in_the_compare_active_tree_opens_the_jewel_in_items(cx: &mut TestAppContext) {
    let opened = open_rich(Game::Poe1, cx);
    assert!(opened.is_ok(), "{:?}", opened.as_ref().err());
    let Ok(mut opened) = opened else {
        return;
    };
    let item_id = socket_jewel(&mut opened, &[2, 5], JEWEL);
    assert!(item_id.is_ok(), "{item_id:?}");
    let Ok(item_id) = item_id else {
        return;
    };

    opened
        .app
        .update(opened.cx, |app, cx| app.select_tab(TabId::Compare, cx));
    opened.cx.run_until_parked();
    let compare = opened
        .app
        .read_with(opened.cx, |app, _| app.compare_tab().clone());
    let model = compare.read_with(opened.cx, |tab, _| tab.model().clone());
    model.update(opened.cx, |model, cx| {
        model.run(|session| session.add_compared_build(RIVAL_XML, "Rival"), cx);
    });
    compare.update(opened.cx, |tab, cx| tab.show(CompareSubView::Tree, cx));
    opened.cx.run_until_parked();
    let _ = opened.cx.refresh();
    opened.cx.run_until_parked();

    let active = opened
        .cx
        .update(|_, cx| compare.read(cx).shown_trees(cx).into_iter().next());
    assert!(active.is_some(), "the Compare tab shows the active tree");
    let Some(active) = active else {
        return;
    };
    let items = active.update(opened.cx, |tab, cx| {
        tab.node_menu(5, point(px(0.), px(0.)), cx)
    });
    let ran = run(&items, "Edit jewel", opened.cx);
    assert!(ran.is_ok(), "{ran:?}");

    assert_eq!(
        opened.app.read_with(opened.cx, |app, _| app.active_tab()),
        Some(TabId::Items),
        "Edit jewel switches to the Items tab"
    );
    let opened_id = opened.session.read_with(opened.cx, |session, _| {
        session
            .build()
            .and_then(|b| b.display_item.as_ref().and_then(|d| d.saved_id))
    });
    assert_eq!(
        opened_id,
        Some(item_id),
        "Edit jewel opens the socketed jewel in the editor"
    );
}

/// The window position of `Brute` (node 2) on the compared tree, in the side-by-side mode.
fn compared_brute(test: &mut CompareTest<'_>) -> Option<(Entity<TreeTab>, gpui::Point<Pixels>)> {
    let compared = trees(test).pop()?;
    let at = compared.read_with(test.cx, |tab, _| {
        let node = tab.tree.as_ref()?.build.graph.node(2)?;
        let at = tab.view.camera()?.project(node.position);
        #[expect(clippy::cast_possible_truncation, reason = "test view pixels")]
        let at = point(px(at.x as f32), px(at.y as f32));
        Some(tab.pointer.origin + at)
    })?;
    Some((compared, at))
}

#[gpui::test]
fn a_node_of_the_compared_tree_shows_the_stat_changes_of_the_compared_build(
    cx: &mut TestAppContext,
) {
    let Some(mut test) = open_tree("compare_tree_preview", cx) else {
        return;
    };
    test.click("compare-tree-overlay");
    let brute = compared_brute(&mut test);
    assert!(brute.is_some(), "the compared tree shows Brute");
    let Some((compared, at)) = brute else {
        return;
    };
    test.cx.simulate_mouse_move(at, None, Modifiers::none());
    test.cx
        .background_executor
        .advance_clock(Duration::from_millis(120));
    test.cx.run_until_parked();
    let preview = compared.read_with(test.cx, |tab, _| {
        tab.diff
            .preview()
            .map(|preview| (preview.node_id, preview.allocated))
    });
    // The compared build has Brute and the active build does not: the preview unallocates it.
    assert_eq!(preview, Some((2, false)));
}

#[gpui::test]
fn a_click_on_the_compared_tree_edits_only_the_compared_build(cx: &mut TestAppContext) {
    let Some(mut test) = open_tree("compare_tree_edit", cx) else {
        return;
    };
    test.click("compare-tree-overlay");
    let active_nodes = |test: &mut CompareTest<'_>| {
        test.session.read_with(test.cx, |session, _| {
            session.build().map(|build| build.allocated_nodes.clone())
        })
    };
    let before = active_nodes(&mut test);
    let at = compared_brute(&mut test).map(|(_, at)| at);
    assert!(at.is_some(), "the compared tree shows Brute");
    if let Some(at) = at {
        test.cx
            .simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        test.cx
            .simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        test.cx.run_until_parked();
    }

    let model = test.model();
    let compared_nodes = model.read_with(test.cx, |model, _| {
        model.compared().map(|b| b.allocated_nodes.clone())
    });
    assert_eq!(compared_nodes, Some(vec![1]), "the click unallocates Brute");
    assert_eq!(
        active_nodes(&mut test),
        before,
        "the active build keeps its nodes"
    );
}

#[gpui::test]
fn the_compared_tree_centers_the_passives_of_each_shown_build(cx: &mut TestAppContext) {
    let Some(mut test) = open_tree("compare_tree_camera", cx) else {
        return;
    };
    test.click("compare-tree-overlay");
    let index = test.shown_index();
    let rival = compared_camera(&mut test);
    assert!(rival.is_some(), "the compared tree has a camera");
    test.compare(&RIVAL_XML.replace("1,2", "1"), "Start");
    assert_ne!(compared_camera(&mut test), rival);
    let model = test.model();
    model.update(test.cx, |model, cx| model.select(index, cx));
    test.cx.run_until_parked();
    assert_eq!(compared_camera(&mut test), rival);
}

fn compared_camera(test: &mut CompareTest<'_>) -> Option<Camera> {
    let compared = trees(test).pop()?;
    compared.read_with(test.cx, |tab, _| tab.view.camera())
}
