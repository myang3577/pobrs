//! Interaction tests of the Preview tab through the shell.

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext,
    VisualTestContext, point, px,
};

use super::PreviewTab;
use crate::sidebar::SidebarEvent;
use crate::tabs::test_shell::{TestShell, open_test_shell};
use crate::tabs::tree::TreeTab;
use crate::{DesktopApp, SessionController, TabId};

const STARTUP_ERROR: &str = "The last build did not open.";

fn select_tab(app: &Entity<DesktopApp>, tab: TabId, cx: &mut VisualTestContext) {
    let sidebar = app.read_with(cx, |app, _| app.sidebar().clone());
    sidebar.update(cx, |_, cx| cx.emit(SidebarEvent::SelectTab(tab)));
    cx.run_until_parked();
}

fn share_code(tab: &Entity<PreviewTab>, cx: &mut VisualTestContext) -> Option<String> {
    tab.read_with(cx, |tab, cx| tab.share_code(cx).map(str::to_owned))
}

/// The share code of the build of the session.
fn exported_code(
    session: &Entity<SessionController>,
    cx: &mut VisualTestContext,
) -> Option<String> {
    session.read_with(cx, |session, _| {
        session
            .build_session()
            .export_build()
            .ok()
            .map(|e| e.share_code)
    })
}

fn set_level(session: &Entity<SessionController>, level: u32, cx: &mut VisualTestContext) {
    session.update(cx, |session, cx| {
        session.set_build_header(
            Some(level),
            "Marauder".to_owned(),
            None,
            Some("Alira".to_owned()),
            cx,
        );
    });
    cx.run_until_parked();
}

/// Imports `xml` and shows the Preview tab.
fn show_build(shell: &mut TestShell<'_>, xml: &str) {
    let xml = xml.to_owned();
    shell.session.update(shell.cx, move |session, cx| {
        session.import_build(xml, pob_build::ImportTarget::New, None, cx);
    });
    shell.cx.run_until_parked();
    select_tab(&shell.app, TabId::Preview, shell.cx);
    shell.cx.update(|window, _| window.refresh());
    shell.cx.run_until_parked();
}

#[gpui::test]
fn shows_the_share_code_of_each_revision_and_keeps_the_banners(cx: &mut TestAppContext) {
    let Some(TestShell {
        app, session, cx, ..
    }) = open_test_shell("preview_share_code", (1400., 900.), cx)
    else {
        return;
    };
    let tab = app.read_with(cx, |app, _| app.preview_tab().clone());
    assert_eq!(share_code(&tab, cx), None, "a hidden tab does not export");

    session.update(cx, |session, cx| session.set_error(STARTUP_ERROR, cx));
    select_tab(&app, TabId::Preview, cx);
    let first = share_code(&tab, cx);
    assert!(first.as_ref().is_some_and(|code| !code.is_empty()));
    assert_eq!(first, exported_code(&session, cx));
    let area = tab.read_with(cx, |tab, cx| tab.code_area().read(cx).text().to_string());
    assert_eq!(Some(area), first, "the box shows the code");
    assert_eq!(
        session.read_with(cx, |session, _| session.error().map(str::to_owned)),
        Some(STARTUP_ERROR.to_owned()),
        "the export keeps the error banner"
    );
    assert!(cx.debug_bounds("preview-title").is_some());

    set_level(&session, 77, cx);
    let edited = share_code(&tab, cx);
    assert!(edited.is_some() && edited != first, "an edit exports again");
    assert_eq!(edited, exported_code(&session, cx));
    assert!(
        cx.debug_bounds("preview-stat-Bandit").is_some(),
        "the saved bandit shows"
    );

    let copy = cx.debug_bounds("preview-copy");
    assert!(copy.is_some(), "Copy shows");
    if let Some(copy) = copy {
        cx.simulate_click(copy.center(), Modifiers::none());
    }
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        edited
    );
}

#[gpui::test]
fn a_hidden_tab_exports_again_when_it_shows(cx: &mut TestAppContext) {
    let Some(TestShell {
        app, session, cx, ..
    }) = open_test_shell("preview_hidden", (1400., 900.), cx)
    else {
        return;
    };
    let tab = app.read_with(cx, |app, _| app.preview_tab().clone());
    select_tab(&app, TabId::Preview, cx);
    let first = share_code(&tab, cx);
    assert!(first.is_some());

    select_tab(&app, TabId::Tree, cx);
    set_level(&session, 12, cx);
    assert_eq!(
        share_code(&tab, cx),
        None,
        "the code of a hidden tab goes stale"
    );

    select_tab(&app, TabId::Preview, cx);
    let shown = share_code(&tab, cx);
    assert!(shown.is_some() && shown != first);
    assert_eq!(shown, exported_code(&session, cx));
}

/// A build with a belt, a flask, a tree jewel, and two socket groups.
const LOADOUT_XML: &str = r#"<PathOfBuilding>
  <Build level="64" className="Marauder" mainSocketGroup="2"/>
  <Tree activeSpec="1"><Spec classId="1" nodes="1,2,5"><Sockets><Socket nodeId="5" itemId="7"/>
  </Sockets></Spec></Tree>
  <Skills activeSkillSet="1"><SkillSet id="1">
    <Skill enabled="false"><Gem nameSpec="Arc" level="12" enabled="true" count="1"/></Skill>
    <Skill enabled="true" slot="Helmet"><Gem nameSpec="Fireball" level="20" quality="20"
      enabled="true" count="1"/></Skill>
  </SkillSet></Skills>
  <Items activeItemSet="1">
    <Item id="4">Rarity: MAGIC
Seething Divine Life Flask of Staunching</Item>
    <Item id="6">Rarity: RARE
Gloom Lash
Leather Belt
+40 to maximum Life</Item>
    <Item id="7">Rarity: MAGIC
Cobalt Jewel of Power</Item>
    <ItemSet id="1"><Slot name="Belt" itemId="6"/><Slot name="Flask 1" itemId="4"/></ItemSet>
  </Items>
</PathOfBuilding>"#;

#[gpui::test]
fn shows_the_gear_with_item_cards_and_the_gem_groups(cx: &mut TestAppContext) {
    let Some(mut shell) = open_test_shell("preview_loadout", (1400., 1200.), cx) else {
        return;
    };
    show_build(&mut shell, LOADOUT_XML);
    for selector in [
        "preview-gear-slot:Belt",
        "preview-gear-slot:Flask 1",
        "preview-gear-jewel:5",
        "preview-gem-group-0",
        "preview-gem-group-1",
    ] {
        assert!(
            shell.cx.debug_bounds(selector).is_some(),
            "{selector} shows"
        );
    }
    assert!(shell.cx.debug_bounds("preview-gear-card").is_none());

    shell.rest_on("preview-gear-slot:Belt");
    assert!(
        shell.cx.debug_bounds("preview-gear-card").is_some(),
        "a hovered item shows its card"
    );
    shell
        .cx
        .simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::none());
    shell.cx.run_until_parked();
    assert!(
        shell.cx.debug_bounds("preview-gear-card").is_none(),
        "the card closes when the pointer leaves"
    );
}

/// A build that allocates the start and the notable `Brute`, with notes in two colours.
const TREE_NOTES_XML: &str = r#"<PathOfBuilding>
  <Build level="12" className="Marauder"/>
  <Tree activeSpec="1"><Spec classId="1" nodes="1,2"/></Tree>
  <Notes>Plan: ^xFF0000fire^7 first</Notes>
</PathOfBuilding>"#;

fn allocated(shell: &TestShell<'_>) -> Vec<u32> {
    shell.session.read_with(shell.cx, |session, _| {
        session
            .build()
            .map_or_else(Vec::new, |build| build.allocated_nodes.clone())
    })
}

/// The read-only tree of the tab.
fn preview_tree(shell: &TestShell<'_>) -> Option<Entity<TreeTab>> {
    let tab = shell
        .app
        .read_with(shell.cx, |app, _| app.preview_tab().clone());
    tab.read_with(shell.cx, |tab, _| {
        tab.tree.as_ref().map(|(tree, _)| tree.clone())
    })
}

/// The window position of node `id` in `tree`, and the zoom of its camera.
fn node_at(
    tree: &Entity<TreeTab>,
    id: u32,
    cx: &VisualTestContext,
) -> Option<(Point<Pixels>, f64)> {
    tree.read_with(cx, |tree, _| {
        let node = tree.tree.as_ref()?.build.graph.node(id)?;
        let camera = tree.view.camera()?;
        let at = camera.project(node.position);
        #[expect(clippy::cast_possible_truncation, reason = "test view pixels")]
        let at = point(px(at.x as f32), px(at.y as f32));
        Some((tree.pointer.origin + at, camera.scale))
    })
}

#[gpui::test]
fn shows_the_notables_a_read_only_tree_and_the_colored_notes(cx: &mut TestAppContext) {
    let Some(mut shell) = open_test_shell("preview_tree_notes", (1400., 1000.), cx) else {
        return;
    };
    show_build(&mut shell, TREE_NOTES_XML);
    for selector in [
        "preview-passive-tree",
        "preview-passives-notables",
        "preview-tree-frame",
        "preview-notes",
    ] {
        assert!(
            shell.cx.debug_bounds(selector).is_some(),
            "{selector} shows"
        );
    }
    assert!(
        shell
            .cx
            .debug_bounds("preview-passives-keystones")
            .is_none()
    );

    let tree = preview_tree(&shell);
    let node = tree.as_ref().and_then(|tree| node_at(tree, 2, shell.cx));
    assert!(node.is_some(), "the tree shows the notable");
    let (Some(tree), Some((at, scale))) = (tree, node) else {
        return;
    };
    shell.cx.simulate_mouse_move(at, None, Modifiers::none());
    shell
        .cx
        .simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    shell
        .cx
        .simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    shell.cx.run_until_parked();
    assert_eq!(allocated(&shell), [1, 2], "a click edits no node");

    let tab = shell
        .app
        .read_with(shell.cx, |app, _| app.preview_tab().clone());
    let page = tab.read_with(shell.cx, |tab, _| tab.scroll.offset());
    shell.cx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), px(-100.))),
        ..ScrollEvent::default()
    });
    shell.cx.run_until_parked();
    let zoomed = node_at(&tree, 2, shell.cx).map(|(_, scale)| scale);
    assert!(
        zoomed.is_some_and(|zoomed| zoomed < scale),
        "the wheel zooms"
    );
    assert_eq!(
        tab.read_with(shell.cx, |tab, _| tab.scroll.offset()),
        page,
        "the page stays"
    );
}

#[gpui::test]
fn hides_the_tree_with_one_node_and_notes_with_only_codes(cx: &mut TestAppContext) {
    let Some(mut shell) = open_test_shell("preview_tree_hidden", (1400., 1000.), cx) else {
        return;
    };
    let xml = TREE_NOTES_XML
        .replace("nodes=\"1,2\"", "nodes=\"1\"")
        .replace("Plan: ^xFF0000fire^7 first", "^xFF0000 ^7");
    show_build(&mut shell, &xml);
    assert!(shell.cx.debug_bounds("preview-title").is_some());
    assert!(shell.cx.debug_bounds("preview-passive-tree").is_none());
    assert!(shell.cx.debug_bounds("preview-notes").is_none());
    assert!(preview_tree(&shell).is_none(), "no tree loads");
}
