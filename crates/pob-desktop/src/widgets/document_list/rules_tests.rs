//! Unit tests for document-agnostic natural sorting, path helpers, breadcrumbs, and move rules.

use super::rules::{
    breadcrumbs, can_move_to, compare_documents, compare_natural, destination_path, folder_of,
    has_separator, is_empty_folder, join_path, name_of, target_folders,
};
use super::{EntryId, EntryKind};

#[test]
fn documents_sort_by_name_and_then_by_folder() {
    let mut paths = [
        "League/Zenith",
        "Boss/Old/Arc",
        "Build 10",
        "Boss/Build 2",
        "Arc",
    ];
    paths.sort_by(|left, right| compare_documents(left, right));
    assert_eq!(
        paths,
        [
            "Arc",
            "Boss/Old/Arc",
            "Boss/Build 2",
            "Build 10",
            "League/Zenith"
        ]
    );
}

#[test]
fn natural_sort_matches_upstream_order() {
    let mut items = vec![
        "build 10",
        "Build 2/x",
        "b",
        "a10",
        "a2b",
        "a2 b",
        "a2",
        "a02",
        "A2",
        "a",
        "10",
        "9",
    ];
    items.sort_by(|left, right| compare_natural(left, right));
    assert_eq!(
        items,
        vec![
            "9",
            "10",
            "a",
            "A2",
            "a02",
            "a2",
            "a2 b",
            "a2b",
            "a10",
            "b",
            "Build 2/x",
            "build 10",
        ]
    );
}

#[test]
fn path_and_breadcrumb_helpers_handle_nested_and_root_entries() {
    assert_eq!(folder_of("Boss/Uber"), "Boss");
    assert_eq!(folder_of("Starter"), "");
    assert_eq!(name_of("Boss/Uber"), "Uber");
    assert_eq!(name_of("Starter"), "Starter");
    assert_eq!(join_path("", "Starter"), "Starter");
    assert_eq!(join_path("Boss", "Uber"), "Boss/Uber");
    assert!(has_separator("a/b"));
    assert!(!has_separator("ab"));
    assert_eq!(
        breadcrumbs("Builds", "Boss/Old"),
        vec![
            ("Builds".to_owned(), String::new()),
            ("Boss".to_owned(), "Boss".to_owned()),
            ("Old".to_owned(), "Boss/Old".to_owned()),
        ]
    );
    assert_eq!(
        breadcrumbs("Atlas trees", "League"),
        vec![
            ("Atlas trees".to_owned(), String::new()),
            ("League".to_owned(), "League".to_owned()),
        ]
    );
}

#[test]
fn move_rules_and_destination_suffixes_match_upstream_rules() {
    let doc = |p: &str| EntryId {
        kind: EntryKind::Document,
        path: p.to_owned(),
    };
    let folder = |p: &str| EntryId {
        kind: EntryKind::Folder,
        path: p.to_owned(),
    };

    assert!(can_move_to(&doc("Acts/A"), ""));
    assert!(!can_move_to(&doc("Acts/A"), "Acts"));
    assert!(!can_move_to(&folder("Acts"), "Acts"));
    assert!(!can_move_to(&folder("Acts"), "Acts/Boss"));
    assert!(can_move_to(&folder("Acts"), "ActsMore"));

    let folders = ["Acts", "Acts/Boss", "Empty"];
    let docs = ["A", "Acts/A", "Acts/A[2]"];

    assert_eq!(destination_path(docs, &doc("B/A"), ""), "A[2]");
    assert_eq!(destination_path(docs, &doc("A"), "Acts"), "Acts/A[3]");
    assert_eq!(destination_path(docs, &doc("A"), "Boss"), "Boss/A");
    assert_eq!(destination_path(docs, &folder("Acts"), "Boss"), "Boss/Acts");

    assert!(is_empty_folder(docs, folders, "Empty"));
    assert!(!is_empty_folder(docs, folders, "Acts"));
    assert_eq!(target_folders(folders, &folder("Acts")), vec!["Empty"]);
}
