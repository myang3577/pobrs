//! The folder chips and the grid of cards of the Builds page, with the mouse and the keys.

use gpui::{Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext};
use pob_desktop::home::builds::BuildsHome;
use pob_desktop::home::document_home::DocumentHome;
use pob_desktop::widgets::document_list::{EntryId, EntryKind};

use super::menus::{BuildsPage, open_with};
use super::visible_paths;

/// Opens the Builds page of a library with `folders` and `builds`, and shows all builds.
fn open_library<'a>(
    label: &str,
    folders: &[&str],
    builds: &[&str],
    cx: &'a mut TestAppContext,
) -> Option<BuildsPage<'a>> {
    let page = open_with(label, folders, builds, cx)?;
    page.home
        .update(page.visual, |home, cx| home.show_folder(String::new(), cx));
    page.visual.run_until_parked();
    Some(page)
}

fn center_of(selector: &'static str, visual: &mut VisualTestContext) -> Point<Pixels> {
    let bounds = visual.debug_bounds(selector);
    assert!(bounds.is_some(), "{selector} shows");
    bounds.unwrap_or_default().center()
}

fn click(selector: &'static str, visual: &mut VisualTestContext) {
    let center = center_of(selector, visual);
    visual.simulate_click(center, Modifiers::default());
    visual.run_until_parked();
}

fn drag(from: &'static str, onto: &'static str, visual: &mut VisualTestContext) {
    let (from, onto) = (center_of(from, visual), center_of(onto, visual));
    let (left, none) = (MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_down(from, left, none);
    visual.simulate_mouse_move(from + (onto - from) * 0.5, left, none);
    visual.simulate_mouse_move(onto, left, none);
    visual.simulate_mouse_up(onto, left, none);
    visual.run_until_parked();
}

fn open_folder(home: &Entity<BuildsHome>, visual: &VisualTestContext) -> String {
    home.read_with(visual, |home, _| home.open_folder().to_owned())
}

/// Runs the action `id` of the row at `folder`, and submits `name` or the confirmation.
fn change_folder(
    home: &Entity<BuildsHome>,
    (id, name): (&'static str, Option<&str>),
    folder: &str,
    visual: &mut VisualTestContext,
) {
    let entry = EntryId {
        kind: EntryKind::Folder,
        path: folder.to_owned(),
    };
    home.update_in(visual, |home, window, cx| {
        home.start_row_action(entry, id, window, cx);
        if let Some(name) = name {
            home.set_pending_name(name, cx);
        }
        home.submit_pending(window, cx);
    });
    visual.run_until_parked();
}

#[gpui::test]
fn a_chip_opens_its_folder_and_shows_its_child_folders(cx: &mut TestAppContext) {
    let folders = ["Acts", "Boss", "Boss/Old"];
    let builds = ["Boss/Old/Uber", "Boss/Pinnacle", "Zenith"];
    let Some(page) = open_library("builds_chips", &folders, &builds, cx) else {
        return;
    };
    let (home, visual) = (&page.home, &mut *page.visual);
    assert_eq!(
        visible_paths(home, visual),
        ["Boss/Pinnacle", "Boss/Old/Uber", "Zenith"]
    );
    assert!(visual.debug_bounds("builds-folder:Boss/Old").is_none());

    click("builds-folder:Boss", visual);
    assert_eq!(
        visible_paths(home, visual),
        ["Boss/Pinnacle", "Boss/Old/Uber"]
    );
    click("builds-folder:Boss/Old", visual);
    assert_eq!(visible_paths(home, visual), ["Boss/Old/Uber"]);

    click("builds-folder:Acts", visual);
    assert!(visual.debug_bounds("builds-empty").is_some());
    assert!(visual.debug_bounds("builds-folder:Boss/Old").is_none());

    click("builds-folder:", visual);
    assert_eq!(open_folder(home, visual), "");
}

#[gpui::test]
fn a_card_or_a_chip_dropped_on_a_chip_moves_there(cx: &mut TestAppContext) {
    let folders = ["Acts", "Boss"];
    let builds = ["Acts/Slam", "Zenith"];
    let Some(page) = open_library("builds_chip_drop", &folders, &builds, cx) else {
        return;
    };
    let (home, visual) = (&page.home, &mut *page.visual);
    drag("builds-card-1", "builds-folder:Boss", visual);
    assert_eq!(visible_paths(home, visual), ["Acts/Slam", "Boss/Zenith"]);

    drag("builds-folder:Acts", "builds-folder:Boss", visual);
    assert_eq!(
        visible_paths(home, visual),
        ["Boss/Acts/Slam", "Boss/Zenith"]
    );

    drag("builds-card-1", "builds-folder:", visual);
    assert_eq!(visible_paths(home, visual), ["Boss/Acts/Slam", "Zenith"]);
}

#[gpui::test]
fn the_page_stays_in_a_renamed_folder_and_leaves_a_deleted_folder(cx: &mut TestAppContext) {
    let folders = ["Boss", "Boss/Old"];
    let builds = ["Boss/Old/Uber", "Zenith"];
    let Some(page) = open_library("builds_open_folder", &folders, &builds, cx) else {
        return;
    };
    let (home, visual) = (&page.home, &mut *page.visual);
    click("builds-folder:Boss", visual);
    click("builds-folder:Boss/Old", visual);
    change_folder(home, ("rename", Some("Bosses")), "Boss", visual);
    assert_eq!(open_folder(home, visual), "Bosses/Old");
    assert_eq!(visible_paths(home, visual), ["Bosses/Old/Uber"]);

    drag("builds-card-0", "builds-folder:Bosses", visual);
    change_folder(home, ("delete", None), "Bosses/Old", visual);
    assert_eq!(open_folder(home, visual), "Bosses");
    assert_eq!(visible_paths(home, visual), ["Bosses/Uber"]);
}

#[gpui::test]
fn the_arrow_keys_move_in_the_grid_and_enter_opens_the_build(cx: &mut TestAppContext) {
    let builds = ["A", "B", "C", "D", "E"];
    let Some(page) = open_library("builds_grid_keys", &[], &builds, cx) else {
        return;
    };
    let (home, visual) = (&page.home, &mut *page.visual);
    let selected = |visual: &VisualTestContext| {
        home.read_with(visual, |home, _| {
            home.selected_index(&home.visible_documents())
        })
    };
    click("builds-card-0", visual);
    for (key, position) in [
        ("right", 1),
        ("down", 3),
        ("left", 2),
        ("up", 0),
        ("end", 4),
        ("home", 0),
    ] {
        visual.simulate_keystrokes(key);
        assert_eq!(selected(visual), Some(position), "after {key}");
    }
    visual.simulate_keystrokes("right enter");
    visual.run_until_parked();
    let is_open = home.read_with(visual, |home, cx| home.card(1, cx).is_open);
    assert!(is_open, "Enter opens the selected build");
}
