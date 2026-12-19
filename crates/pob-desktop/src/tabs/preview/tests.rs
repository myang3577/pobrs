//! Interaction tests of the Preview tab through the shell.

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

use super::PreviewTab;
use crate::sidebar::SidebarEvent;
use crate::tabs::test_shell::{TestShell, open_test_shell};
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
    let xml = LOADOUT_XML.to_owned();
    shell.session.update(shell.cx, move |session, cx| {
        session.import_build(xml, pob_build::ImportTarget::New, None, cx);
    });
    shell.cx.run_until_parked();
    select_tab(&shell.app, TabId::Preview, shell.cx);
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
