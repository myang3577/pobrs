//! The build planner export of `PoE` 2 builds.

use std::path::Path;

use gpui::{Entity, Focusable, TestAppContext, VisualTestContext};
use pob_app::build_planner_default_dir;
use pob_desktop::tabs::import::planner::{BuildPlannerDir, Overwrite, PlannerSection};
use pob_fixtures::DesktopFixture;

use super::{POE2_XML, enter_code, open_import, press_enter};

/// A `PoE` 2 build on the Import/Export tab, with the build planner files in `home`.
fn open_planner<'a>(
    fixture: &DesktopFixture,
    home: &Path,
    cx: &'a mut TestAppContext,
) -> (Entity<PlannerSection>, &'a mut VisualTestContext) {
    let (_, _, tab, cx) = open_import(fixture, cx);
    let dir = build_planner_default_dir(&home.to_string_lossy());
    cx.update(|_, cx| cx.set_global(BuildPlannerDir(dir)));
    enter_code(&tab, POE2_XML, cx);
    press_enter(&tab, cx);
    let planner = tab.read_with(cx, |tab, _| tab.planner().clone());
    (planner, cx)
}

/// The title and text of the popup of the last action.
fn message(
    planner: &Entity<PlannerSection>,
    cx: &mut VisualTestContext,
) -> Option<(&'static str, String)> {
    planner.read_with(cx, |planner, _| {
        planner
            .message_text()
            .map(|(title, text)| (title, text.to_owned()))
    })
}

/// Runs an export without overwriting, and returns its popup.
fn export(
    planner: &Entity<PlannerSection>,
    what: Overwrite,
    cx: &mut VisualTestContext,
) -> (&'static str, String) {
    planner.update(cx, |planner, cx| planner.export(what, false, cx));
    cx.run_until_parked();
    message(planner, cx).unwrap_or_default()
}

#[gpui::test]
fn exports_the_selected_sets_and_asks_before_it_overwrites(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("import_planner") else {
        return;
    };
    let home = fixture.root().join("home");
    let (planner, cx) = open_planner(&fixture, &home, cx);
    let shown = planner.read_with(cx, PlannerSection::display_path);
    assert!(
        shown.starts_with(".../Path of Exile 2/BuildPlanner/Unnamed Build [")
            && shown.ends_with("].build"),
        "{shown}"
    );

    let name = planner.read_with(cx, |planner, _| planner.name_input().clone());
    let handle = name.read_with(cx, Focusable::focus_handle);
    cx.update(|window, cx| window.focus(&handle, cx));
    cx.simulate_input("Spark/Witch");
    cx.run_until_parked();
    let path = planner.read_with(cx, |planner, _| planner.path().to_owned());
    assert!(path.contains("Spark-Witch ["), "{path}");

    let (title, text) = export(&planner, Overwrite::Selected, cx);
    assert_eq!(title, "Success");
    assert!(text.starts_with("Build file exported successfully to:\n.../Path of Exile 2"));
    assert!(Path::new(&path).exists());

    planner.update(cx, PlannerSection::close_message);
    let (title, text) = export(&planner, Overwrite::Selected, cx);
    assert_eq!(title, "Overwrite?");
    assert!(text.starts_with("A file already exists at:"));
    planner.update(cx, PlannerSection::overwrite);
    cx.run_until_parked();
    assert_eq!(
        message(&planner, cx).map(|(title, _)| title),
        Some("Success")
    );
}

#[gpui::test]
fn shows_the_full_path_and_exports_every_loadout(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("import_planner_loadouts") else {
        return;
    };
    let home = fixture.root().join("home");
    let (planner, cx) = open_planner(&fixture, &home, cx);
    planner.update(cx, |planner, cx| planner.set_show_full_path(true, cx));
    let (title, text) = export(&planner, Overwrite::Loadouts, cx);
    assert_eq!(title, "Loadout export");
    assert!(text.starts_with("Wrote 1 file(s):\n"), "{text}");
    assert!(
        text.contains(&home.to_string_lossy().to_string()),
        "full paths: {text}"
    );
    assert!(text.contains("Unnamed Build - Default ["), "{text}");
}
