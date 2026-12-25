//! The import into the open build: the chosen parts become new sets that the build shows.

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_build::SetKind;
use pob_desktop::SessionController;
use pob_desktop::home::builds::BuildsHome;
use pob_desktop::home::builds::import::ImportPanel;
use pob_desktop::home::builds::import::mode::ImportMode;
use pob_desktop::home::document_home::DocumentHome;

use super::{enter_code, notice, open_import, press_enter, show_import};
use crate::support::app::new_fixture;

/// A build with content in each part.
const SOURCE_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="42" className="Marauder"/><Tree activeSpec="1"><Spec title="Boss" treeVersion="3_30" classId="1" nodes="2"/></Tree><Skills activeSkillSet="1"><SkillSet id="1" title="Boss"><Skill enabled="true"><Gem nameSpec="Fireball" level="20" enabled="true"/></Skill></SkillSet></Skills><Items activeItemSet="1"><Item id="1">Rarity: NORMAL
Iron Hat</Item><ItemSet id="1" title="Boss"><Slot name="Helmet" itemId="1"/></ItemSet></Items><Config activeConfigSet="1"><ConfigSet id="1" title="Boss"><Input name="enemyLevel" number="84"/></ConfigSet></Config></PathOfBuilding>"#;

/// The number of trees, skill sets, item sets, and config sets of the open build.
fn set_counts(session: &Entity<SessionController>, cx: &mut VisualTestContext) -> [usize; 4] {
    session.read_with(cx, |session, _| {
        session.build().map_or([0; 4], |build| {
            let sets = &build.sets;
            [
                sets.tree_specs.len(),
                sets.skill_sets.len(),
                sets.item_sets.len(),
                sets.config_sets.len(),
            ]
        })
    })
}

/// The panel with [`SOURCE_XML`] for the open build.
fn choose_into(panel: &Entity<ImportPanel>, cx: &mut VisualTestContext) {
    enter_code(panel, SOURCE_XML, cx);
    panel.update(cx, |panel, cx| panel.choose_mode(ImportMode::Into, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn the_open_build_gets_all_parts_in_one_undo_step(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_parts_all") else {
        return;
    };
    let (app, session, panel, cx) = open_import(&fixture, cx);
    session.update(cx, |session, cx| {
        session.run_edit(|session| session.update_notes("Mine".to_owned()), cx);
    });
    cx.run_until_parked();
    let before = set_counts(&session, cx);
    choose_into(&panel, cx);
    for selector in [
        "import-part-Tree",
        "import-part-Skills",
        "import-part-Gear",
        "import-part-Config",
    ] {
        assert!(cx.debug_bounds(selector).is_some(), "{selector}");
    }
    press_enter(&panel, cx);

    assert_eq!(set_counts(&session, cx), before.map(|count| count + 1));
    let (notes, shown) = session.read_with(cx, |session, _| {
        let build = session.build();
        let shown = build.and_then(|build| {
            let sets = &build.sets;
            let active = sets.tree_specs.iter().find(|s| s.id == sets.active_spec)?;
            Some(active.title.clone())
        });
        (build.map(|build| build.notes.clone()), shown)
    });
    assert_eq!(shown.as_deref(), Some("Boss"), "the build shows the part");
    assert_eq!(notes.as_deref(), Some("Mine"), "the open build stays");
    assert!(!app.read_with(cx, |app, _| app.is_builds_home_open()));
    let notice = notice(cx);
    assert!(
        notice.starts_with("Added the tree, skills, gear, and config to your current build."),
        "{notice}"
    );

    session.update(cx, SessionController::undo);
    cx.run_until_parked();
    assert_eq!(set_counts(&session, cx), before);
}

#[gpui::test]
fn the_open_build_gets_only_the_chosen_parts(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_parts_some") else {
        return;
    };
    let (_, session, panel, cx) = open_import(&fixture, cx);
    let before = set_counts(&session, cx);
    choose_into(&panel, cx);
    let leave_out = |parts: &[SetKind], cx: &mut VisualTestContext| {
        panel.update(cx, |panel, cx| {
            for &part in parts {
                panel.choose_part(part, false, cx);
            }
        });
    };
    leave_out(&[SetKind::TreeSpec, SetKind::ItemSet], cx);
    assert!(panel.read_with(cx, ImportPanel::can_submit));
    leave_out(&[SetKind::SkillSet, SetKind::ConfigSet], cx);
    assert!(!panel.read_with(cx, ImportPanel::can_submit), "no part");

    panel.update(cx, |panel, cx| {
        panel.choose_part(SetKind::SkillSet, true, cx);
    });
    press_enter(&panel, cx);
    let [trees, skills, items, configs] = before;
    assert_eq!(
        set_counts(&session, cx),
        [trees, skills + 1, items, configs]
    );
}

#[gpui::test]
fn the_notice_names_the_loadouts_that_the_import_cannot_keep(cx: &mut TestAppContext) {
    const LOADOUTS_XML: &str = r#"<PathOfBuilding><Build targetVersion="3_0" level="90" className="Marauder"/><Tree activeSpec="1"><Spec title="Map" treeVersion="3_30" classId="1" nodes=""/><Spec title="Bosses" treeVersion="3_30" classId="1" nodes=""/></Tree><Skills activeSkillSet="1"><SkillSet id="1"/></Skills><Items activeItemSet="1"><ItemSet id="1"/></Items><Config activeConfigSet="1"><ConfigSet id="1"/></Config></PathOfBuilding>"#;
    let Some(fixture) = new_fixture("import_parts_loadouts") else {
        return;
    };
    let (app, session, panel, cx) = open_import(&fixture, cx);
    enter_code(&panel, LOADOUTS_XML, cx);
    press_enter(&panel, cx);
    let loadouts = |cx: &mut VisualTestContext| {
        session.read_with(cx, |session, _| {
            session.build().map(|build| build.sets.loadouts.len())
        })
    };
    assert_eq!(loadouts(cx), Some(2));

    let panel = show_import(&app, cx);
    choose_into(&panel, cx);
    press_enter(&panel, cx);
    let notice = notice(cx);
    assert!(notice.contains("Lost loadouts: Map, Bosses."), "{notice}");
    session.update(cx, SessionController::undo);
    cx.run_until_parked();
    assert_eq!(loadouts(cx), Some(2));
}

/// Chooses the file at `path` on the Builds page.
fn choose_file(home: &Entity<BuildsHome>, path: std::path::PathBuf, cx: &mut VisualTestContext) {
    home.update(cx, BuildsHome::choose_file);
    cx.simulate_path_prompt_response(move |_| Some(vec![path.clone()]));
    cx.run_until_parked();
}

#[gpui::test]
fn a_chosen_file_reads_as_a_pasted_code(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_file") else {
        return;
    };
    let xml = fixture.root().join("boss.xml");
    assert!(std::fs::write(&xml, SOURCE_XML).is_ok());
    let planner = fixture.root().join("mage.build");
    let text = r#"{"name":"Frost Mage","passives":[],"skills":[],"inventory_slots":[]}"#;
    assert!(std::fs::write(&planner, text).is_ok());
    let (app, session, panel, cx) = open_import(&fixture, cx);
    let Some(home) = app.read_with(cx, |app, _| app.builds_home()) else {
        return;
    };

    choose_file(&home, planner, cx);
    let name = panel.read_with(cx, |panel, _| {
        panel.build_preview().and_then(|build| build.name.clone())
    });
    assert_eq!(name.as_deref(), Some("Frost Mage"));

    choose_file(&home, xml, cx);
    let parts = panel.read_with(cx, |panel, _| panel.chosen_parts());
    assert_eq!(parts.len(), 4);
    press_enter(&panel, cx);
    let level = session.read_with(cx, |session, _| session.build().map(|build| build.level));
    assert_eq!(level, Some(42));
    assert!(!app.read_with(cx, |app, _| app.is_builds_home_open()));
}

#[gpui::test]
fn a_file_that_cannot_be_read_shows_why(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_file_missing") else {
        return;
    };
    let missing = fixture.root().join("missing.build");
    let (app, _, _, cx) = open_import(&fixture, cx);
    let Some(home) = app.read_with(cx, |app, _| app.builds_home()) else {
        return;
    };
    choose_file(&home, missing, cx);
    assert!(home.read_with(cx, |home, _| home.banner().is_some_and(|b| b.is_error)));
}
