//! Context menus of the Builds home list: build rows, folder rows, empty space, and
//! keyboard open (`Shift+F10` / Menu key).

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px};
use pob_desktop::home::builds::BuildsHome;
use pob_desktop::home::document_home::DocumentHome;
use pob_desktop::widgets::document_list::menu::reveal_in_file_manager_label;
use pob_desktop::widgets::document_list::{EntryId, EntryKind};
use pob_desktop::{DesktopApp, SessionController};
use pob_fixtures::DesktopFixture;
use rubigo::{IconName, MenuItem};

use super::{active_build_name, open_builds_home, save_library, visible_paths};
use crate::shell::{open_shell, write_both_games};
use crate::support::app::new_fixture;

fn row(kind: EntryKind, path: &str) -> EntryId {
    EntryId {
        kind,
        path: path.to_owned(),
    }
}

fn labels(items: &[MenuItem]) -> Vec<&str> {
    items
        .iter()
        .map(|item| item.label().unwrap_or("|"))
        .collect()
}

fn find_entry<'a>(items: &'a [MenuItem], label: &str) -> &'a MenuItem {
    let found = items.iter().find(|item| item.label() == Some(label));
    assert!(
        found.is_some(),
        "expected menu entry {label:?} in {:?}",
        labels(items)
    );
    found.unwrap_or(&items[0])
}

fn run_entry(items: &[MenuItem], label: &str, visual: &mut VisualTestContext) {
    let item = find_entry(items, label);
    assert!(!item.is_disabled(), "{label:?} should be enabled");
    visual.update(|window, cx| item.run(window, cx));
    visual.run_until_parked();
}

pub(super) struct BuildsPage<'a> {
    _fixture: DesktopFixture,
    app: Entity<DesktopApp>,
    session: Entity<SessionController>,
    pub(super) home: Entity<BuildsHome>,
    pub(super) visual: &'a mut VisualTestContext,
}

pub(super) fn open_with<'a>(
    name: &str,
    folders: &[&str],
    builds: &[&str],
    cx: &'a mut TestAppContext,
) -> Option<BuildsPage<'a>> {
    let fixture = new_fixture(name)?;
    let data_dir = write_both_games(&fixture);
    let (app, session, visual) = open_shell(&fixture, data_dir, cx);
    save_library(&session, visual, folders, builds);
    visual.run_until_parked();
    let home = open_builds_home(&app, visual)?;
    Some(BuildsPage {
        _fixture: fixture,
        app,
        session,
        home,
        visual,
    })
}

fn expect_pending_and_cancel(
    home: &Entity<BuildsHome>,
    expected: &'static str,
    visual: &mut VisualTestContext,
) {
    assert_eq!(
        home.read_with(visual, |h, _| h.pending_label()),
        Some(expected.to_owned())
    );
    home.update_in(visual, BuildsHome::cancel_pending);
    visual.run_until_parked();
}

#[gpui::test]
fn build_row_menu_opens_renames_duplicates_reveals_and_deletes(cx: &mut TestAppContext) {
    let Some(f) = open_with("builds_row_menu", &["Boss"], &["Alpha", "Beta"], cx) else {
        return;
    };
    let alpha = row(EntryKind::Document, "Alpha");
    let reveal = reveal_in_file_manager_label();
    let items = f
        .home
        .update(f.visual, |h, cx| h.row_menu(alpha.clone(), cx));
    assert_eq!(
        labels(&items),
        [
            "Open",
            "|",
            "Rename",
            "Duplicate",
            "|",
            "Copy",
            "Cut",
            "|",
            reveal,
            "|",
            "Delete",
        ]
    );
    assert!(find_entry(&items, "Delete").is_danger());
    assert_eq!(find_entry(&items, "Open").shortcut_label(), Some("Enter"));
    assert_eq!(find_entry(&items, "Rename").shortcut_label(), Some("F2"));

    run_entry(&items, "Rename", f.visual);
    expect_pending_and_cancel(&f.home, "Rename Build", f.visual);
    run_entry(&items, "Duplicate", f.visual);
    expect_pending_and_cancel(&f.home, "Copy Build", f.visual);
    run_entry(&items, "Delete", f.visual);
    expect_pending_and_cancel(&f.home, "Confirm Delete", f.visual);

    // Show in Finder/Explorer resolves the .xml file and reports missing entries cleanly.
    let reveal_item = find_entry(&items, reveal);
    assert!(!reveal_item.is_disabled());
    assert_eq!(reveal_item.icon_name(), Some(IconName::FolderSearch));
    let disk_path = f
        .home
        .read_with(f.visual, |h, cx| h.entry_disk_path(&alpha, cx));
    assert!(
        disk_path.as_ref().is_ok_and(|p| p.ends_with("Alpha.xml")),
        "expected Alpha.xml path, got {disk_path:?}"
    );
    let missing_items = f.home.update(f.visual, |h, cx| {
        h.row_menu(row(EntryKind::Document, "Missing"), cx)
    });
    run_entry(&missing_items, reveal, f.visual);
    assert!(
        f.home
            .read_with(f.visual, |h, _| h.banner().is_some_and(|b| b.is_error)),
        "missing entry reports an error banner"
    );

    // Open loads Alpha and leaves the home page.
    let open_items = f.home.update(f.visual, |h, cx| h.row_menu(alpha, cx));
    run_entry(&open_items, "Open", f.visual);
    assert!(!f.app.read_with(f.visual, |a, _| a.is_builds_home_open()));
    assert_eq!(
        active_build_name(&f.session, f.visual).as_deref(),
        Some("Alpha")
    );
}

#[gpui::test]
fn build_row_menu_copy_and_cut_paste_via_empty_space_menu(cx: &mut TestAppContext) {
    let Some(f) = open_with(
        "builds_copy_cut_paste_menu",
        &["Boss"],
        &["Alpha", "Beta"],
        cx,
    ) else {
        return;
    };
    let alpha_items = f.home.update(f.visual, |h, cx| {
        h.row_menu(row(EntryKind::Document, "Alpha"), cx)
    });

    // Copy Alpha -> enter Boss -> Paste creates Boss/Alpha.
    run_entry(&alpha_items, "Copy", f.visual);
    let boss_items = f.home.update(f.visual, |h, cx| {
        h.row_menu(row(EntryKind::Folder, "Boss"), cx)
    });
    run_entry(&boss_items, "Open", f.visual);
    let empty_items = f.home.update(f.visual, |h, cx| h.empty_menu(cx));
    assert_eq!(
        labels(&empty_items),
        ["New build", "New folder", "|", "Paste"]
    );
    run_entry(&empty_items, "Paste", f.visual);
    assert_eq!(
        visible_paths(&f.home, f.visual),
        vec!["Boss/Alpha".to_owned()]
    );

    // Cut Boss/Alpha -> open the top folder -> Paste moves it there as Alpha[2].
    let copied_items = f.home.update(f.visual, |h, cx| {
        h.row_menu(row(EntryKind::Document, "Boss/Alpha"), cx)
    });
    run_entry(&copied_items, "Cut", f.visual);
    f.home
        .update(f.visual, |h, cx| h.show_folder(String::new(), cx));
    f.visual.run_until_parked();
    let root_empty = f.home.update(f.visual, |h, cx| h.empty_menu(cx));
    run_entry(&root_empty, "Paste", f.visual);
    let paths = visible_paths(&f.home, f.visual);
    assert!(
        paths.iter().any(|p| p == "Alpha[2]"),
        "Cut + Paste moved Boss/Alpha to root: {paths:?}"
    );
}

#[gpui::test]
fn the_menu_of_the_top_folder_works_there_while_another_folder_is_open(cx: &mut TestAppContext) {
    let Some(f) = open_with("builds_top_folder_menu", &["Boss"], &["Boss/Alpha"], cx) else {
        return;
    };
    let show_boss = |visual: &mut VisualTestContext| {
        f.home
            .update(visual, |h, cx| h.show_folder("Boss".to_owned(), cx));
        visual.run_until_parked();
    };
    show_boss(f.visual);
    let items = f.home.update(f.visual, |h, cx| {
        h.row_menu(row(EntryKind::Document, "Boss/Alpha"), cx)
    });
    run_entry(&items, "Cut", f.visual);
    let items = f.home.update(f.visual, |h, cx| h.top_folder_menu(cx));
    run_entry(&items, "Paste", f.visual);
    let paths = visible_paths(&f.home, f.visual);
    assert!(paths.iter().any(|path| path == "Alpha"), "{paths:?}");

    show_boss(f.visual);
    let items = f.home.update(f.visual, |h, cx| h.top_folder_menu(cx));
    run_entry(&items, "New folder", f.visual);
    f.home.update_in(f.visual, |h, window, cx| {
        h.set_pending_name("Acts", cx);
        h.submit_pending(window, cx);
    });
    f.visual.run_until_parked();
    assert!(f.visual.debug_bounds("builds-folder:Acts").is_some());
}

#[gpui::test]
fn folder_row_menu_and_empty_space_menu_actions_work(cx: &mut TestAppContext) {
    let Some(f) = open_with(
        "builds_folder_empty_menu",
        &["Boss", "Empty"],
        &["Alpha"],
        cx,
    ) else {
        return;
    };

    // Empty-space Paste is disabled while the clipboard is empty.
    let empty_items = f.home.update(f.visual, |h, cx| h.empty_menu(cx));
    assert_eq!(
        labels(&empty_items),
        ["New build", "New folder", "|", "Paste"]
    );
    assert!(find_entry(&empty_items, "Paste").is_disabled());
    run_entry(&empty_items, "New folder", f.visual);
    expect_pending_and_cancel(&f.home, "New Folder", f.visual);

    let boss = row(EntryKind::Folder, "Boss");
    let reveal = reveal_in_file_manager_label();
    let folder_items = f
        .home
        .update(f.visual, |h, cx| h.row_menu(boss.clone(), cx));
    assert_eq!(
        labels(&folder_items),
        [
            "Open",
            "|",
            "New build here",
            "New folder",
            "|",
            "Rename",
            "|",
            reveal,
            "|",
            "Delete",
        ]
    );
    assert!(find_entry(&folder_items, "Delete").is_danger());

    // Show in Finder/Explorer resolves the folder directory on disk.
    let reveal_item = find_entry(&folder_items, reveal);
    assert!(!reveal_item.is_disabled());
    assert_eq!(reveal_item.icon_name(), Some(IconName::FolderSearch));
    let folder_disk = f
        .home
        .read_with(f.visual, |h, cx| h.entry_disk_path(&boss, cx));
    assert!(
        folder_disk
            .as_ref()
            .is_ok_and(|p| p.ends_with("Boss") && p.is_dir()),
        "expected Boss directory path, got {folder_disk:?}"
    );

    run_entry(&folder_items, "Rename", f.visual);
    expect_pending_and_cancel(&f.home, "Rename Folder", f.visual);

    // New folder opens the folder and starts New Folder inside it.
    run_entry(&folder_items, "New folder", f.visual);
    assert_eq!(
        f.home
            .read_with(f.visual, |h, _| h.open_folder().to_owned()),
        "Boss"
    );
    assert_eq!(
        f.home.read_with(f.visual, |h, _| h.pending_label()),
        Some("New Folder".to_owned())
    );
    f.home.update_in(f.visual, |h, window, cx| {
        h.set_pending_name("Sub", cx);
        h.submit_pending(window, cx);
    });
    f.visual.run_until_parked();
    assert!(f.visual.debug_bounds("builds-folder:Boss/Sub").is_some());

    // Delete removes an empty folder immediately.
    f.home
        .update(f.visual, |h, cx| h.show_folder(String::new(), cx));
    f.visual.run_until_parked();
    let empty_folder_items = f.home.update(f.visual, |h, cx| {
        h.row_menu(row(EntryKind::Folder, "Empty"), cx)
    });
    run_entry(&empty_folder_items, "Delete", f.visual);
    let _ = f.visual.refresh();
    assert!(f.visual.debug_bounds("builds-folder:Boss").is_some());
    assert!(f.visual.debug_bounds("builds-folder:Empty").is_none());

    // New build here leaves the home page and creates a new unnamed build.
    let boss_items = f.home.update(f.visual, |h, cx| h.row_menu(boss, cx));
    run_entry(&boss_items, "New build here", f.visual);
    assert!(!f.app.read_with(f.visual, |a, _| a.is_builds_home_open()));
    assert_eq!(active_build_name(&f.session, f.visual), None);
}

#[gpui::test]
fn right_click_and_shift_f10_open_build_list_menus(cx: &mut TestAppContext) {
    let Some(f) = open_with("builds_menu_interactions", &[], &["Alpha", "Beta"], cx) else {
        return;
    };
    let _ = f.visual.refresh();

    let row0 = f.visual.debug_bounds("builds-card-0");
    let row1 = f.visual.debug_bounds("builds-card-1");
    let list_bounds = f.visual.debug_bounds("builds-list");
    assert!(
        row0.is_some() && row1.is_some() && list_bounds.is_some(),
        "the cards and their area paint"
    );
    let (Some(row0), Some(row1), Some(list_bounds)) = (row0, row1, list_bounds) else {
        return;
    };

    // Right-click row 0 -> Down Down Enter chooses "Rename".
    f.visual
        .simulate_mouse_down(row0.center(), MouseButton::Right, Modifiers::none());
    f.visual.simulate_keystrokes("down down enter");
    f.visual.run_until_parked();
    expect_pending_and_cancel(&f.home, "Rename Build", f.visual);

    // Click row 1 to select it and focus the list, then press Shift+F10 -> Down Enter ("Rename").
    f.visual.simulate_click(row1.center(), Modifiers::none());
    f.visual.run_until_parked();
    let _ = f.visual.refresh();
    f.visual.simulate_keystrokes("shift-f10");
    f.visual.run_until_parked();
    let _ = f.visual.refresh();
    let popup = f.visual.debug_bounds("menu-popup");
    assert!(popup.is_some(), "Shift+F10 opens the selected row's menu");
    if let Some(popup) = popup {
        assert!(
            popup.origin.y >= row1.top(),
            "menu opens at row 1 (popup={:?}, row1={:?})",
            popup.origin,
            row1,
        );
    }
    f.visual.simulate_keystrokes("down enter");
    f.visual.run_until_parked();
    expect_pending_and_cancel(&f.home, "Rename Build", f.visual);

    // Right-click empty space below the cards -> Down Down Enter chooses "New folder".
    let empty_pt = point(list_bounds.left() + px(20.), list_bounds.bottom() - px(12.));
    assert!(
        empty_pt.y > row1.bottom(),
        "the page has empty space below the two cards"
    );
    f.visual
        .simulate_mouse_down(empty_pt, MouseButton::Right, Modifiers::none());
    f.visual.simulate_keystrokes("down down enter");
    f.visual.run_until_parked();
    expect_pending_and_cancel(&f.home, "New Folder", f.visual);
}
