//! The planner files of `PoE` 2 builds, in their dialog.

use std::path::Path;

use gpui::{Entity, Focusable, TestAppContext, VisualTestContext};
use pob_build::build_planner_default_dir;
use pob_desktop::header::share::planner::{BuildPlannerDir, ExportKind, PlannerSection};
use pob_fixtures::DesktopFixture;

use super::build_sharing::open_share;
use super::{POE2_XML, enter_code, open_import, press_enter};
use crate::support::app::new_fixture;

/// The dialog of the planner files of a `PoE` 2 build, with the files in `home`.
fn open_planner<'a>(
    fixture: &DesktopFixture,
    home: &Path,
    cx: &'a mut TestAppContext,
) -> (Entity<PlannerSection>, &'a mut VisualTestContext) {
    let (app, _, tab, cx) = open_import(fixture, cx);
    let dir = build_planner_default_dir(&home.to_string_lossy());
    cx.update(|_, cx| cx.set_global(BuildPlannerDir(dir)));
    enter_code(&tab, POE2_XML, cx);
    press_enter(&tab, cx);
    let share = open_share(&app, cx);
    share.update(cx, |share, cx| share.set_planner_open(true, cx));
    cx.run_until_parked();
    let planner = share.read_with(cx, |share, _| share.planner().clone());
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
    what: ExportKind,
    cx: &mut VisualTestContext,
) -> (&'static str, String) {
    planner.update(cx, |planner, cx| planner.export(what, cx));
    cx.run_until_parked();
    message(planner, cx).unwrap_or_default()
}

fn confirm_overwrite(planner: &Entity<PlannerSection>, cx: &mut VisualTestContext) {
    planner.update(cx, PlannerSection::overwrite);
    cx.run_until_parked();
    assert_eq!(
        message(planner, cx).map(|(title, _)| title),
        Some("Success")
    );
}

#[gpui::test]
fn exports_the_selected_sets_and_asks_before_it_overwrites(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_planner") else {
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

    let (title, text) = export(&planner, ExportKind::Selected, cx);
    assert_eq!(title, "Success");
    assert!(text.starts_with("Build file exported successfully to:\n.../Path of Exile 2"));
    assert!(Path::new(&path).exists());

    planner.update(cx, PlannerSection::close_message);
    let (title, text) = export(&planner, ExportKind::Selected, cx);
    assert_eq!(title, "Overwrite?");
    assert!(text.starts_with("A file already exists at:"));
    confirm_overwrite(&planner, cx);
}

#[gpui::test]
fn shows_the_full_path_and_exports_every_loadout(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("import_planner_loadouts") else {
        return;
    };
    let home = fixture.root().join("home");
    let (planner, cx) = open_planner(&fixture, &home, cx);
    planner.update(cx, |planner, cx| planner.set_show_full_path(true, cx));
    let (title, text) = export(&planner, ExportKind::Loadouts, cx);
    assert_eq!(title, "Loadout export");
    assert!(text.starts_with("Wrote 1 file(s):\n"), "{text}");
    assert!(
        text.contains(&home.to_string_lossy().to_string()),
        "full paths: {text}"
    );
    assert!(text.contains("Unnamed Build - Default ["), "{text}");
}

fn enter_path(planner: &Entity<PlannerSection>, path: &Path, cx: &mut VisualTestContext) {
    let field = planner.read_with(cx, |planner, _| planner.path_input().clone());
    field.update_in(cx, |field, window, cx| {
        use gpui::EntityInputHandler as _;
        let len = field.text().len();
        field.replace_text_in_range(Some(0..len), &path.to_string_lossy(), window, cx);
    });
}

#[gpui::test]
fn overwrite_uses_the_original_destination_when_the_path_changes(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("planner_original_path") else {
        return;
    };
    let a = fixture.root().join("a.build");
    let b = fixture.root().join("b.build");
    assert!(std::fs::write(&a, "original A").is_ok());
    assert!(std::fs::write(&b, "original B").is_ok());
    let (planner, cx) = open_planner(&fixture, fixture.root(), cx);
    planner.update(cx, |planner, cx| planner.set_show_full_path(true, cx));
    enter_path(&planner, &a, cx);
    planner.update(cx, |planner, cx| planner.export(ExportKind::Selected, cx));
    enter_path(&planner, &b, cx);
    cx.run_until_parked();
    let (title, text) = message(&planner, cx).unwrap_or_default();
    assert_eq!(title, "Overwrite?");
    assert!(text.contains(a.to_string_lossy().as_ref()));

    confirm_overwrite(&planner, cx);
    assert!(std::fs::read_to_string(a).is_ok_and(|text| text.contains("Unnamed Build")));
    assert_eq!(
        std::fs::read_to_string(b).ok().as_deref(),
        Some("original B")
    );
}

#[gpui::test]
fn a_truncated_path_is_the_displayed_and_exported_path(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("planner_long_path") else {
        return;
    };
    let directory = fixture.root().join("long".repeat(32));
    let path = directory.join("build".repeat(45));
    let expected: String = path.to_string_lossy().chars().take(260).collect();
    let (planner, cx) = open_planner(&fixture, fixture.root(), cx);
    planner.update(cx, |planner, cx| planner.set_show_full_path(true, cx));
    enter_path(&planner, &path, cx);
    let (path, field) = planner.read_with(cx, |planner, cx| {
        (
            planner.path().to_owned(),
            planner.path_input().read(cx).text().to_string(),
        )
    });
    assert_eq!(field, expected);
    assert_eq!(path, expected);

    let (title, _) = export(&planner, ExportKind::Selected, cx);
    assert_eq!(title, "Success");
    assert!(Path::new(&expected).is_file());
}

#[gpui::test]
fn dragging_the_description_grip_resizes_the_field(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton, point, px};

    let Some(fixture) = new_fixture("planner_description_resize") else {
        return;
    };
    let (_, cx) = open_planner(&fixture, fixture.root(), cx);
    let before = cx.debug_bounds("planner-description");
    let grip = cx.debug_bounds("planner-description-resize");
    assert!(
        before.is_some() && grip.is_some(),
        "expected a Description with a resize handle"
    );
    let (Some(before), Some(grip)) = (before, grip) else {
        return;
    };
    let start = grip.center();
    let moved = start + point(px(-60.), px(38.));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(
        start + point(px(-4.), px(4.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.simulate_mouse_move(moved, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(moved, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("planner-description").is_some_and(|after| {
        after.size.width < before.size.width && after.size.height > before.size.height
    }));
}
