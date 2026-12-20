//! Unit tests for `Saved builds` list filtering, natural sorting, path helpers, and move rules.

use pob_build::{SavedBuildEntry, SavedBuildList, SavedFolderEntry, SavedKind};
use pob_core::Game;
use pob_session::settings::BuildSort;

use super::rules::{
    BuildQuery, GAME_FILTERS, SelectedRow, breadcrumbs, can_move_to, character_text,
    compare_natural, destination_path, folder_of, game_badge, game_filter_label, has_separator,
    is_empty_folder, join_path, name_of, search_placeholder, target_folders, visible_rows,
};

fn build_entry(
    path: &str,
    level: Option<u32>,
    class_name: Option<&str>,
    ascend_class_name: Option<&str>,
    modified: Option<u64>,
) -> SavedBuildEntry {
    SavedBuildEntry {
        path: path.to_owned(),
        game: Some(Game::Poe1),
        level,
        class_name: class_name.map(str::to_owned),
        ascend_class_name: ascend_class_name.map(str::to_owned),
        modified,
    }
}

fn folder_entry(path: &str, modified: Option<u64>) -> SavedFolderEntry {
    SavedFolderEntry {
        path: path.to_owned(),
        modified,
    }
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
fn path_and_character_helpers_handle_nested_and_root_entries() {
    assert_eq!(folder_of("Boss/Uber"), "Boss");
    assert_eq!(folder_of("Starter"), "");
    assert_eq!(name_of("Boss/Uber"), "Uber");
    assert_eq!(name_of("Starter"), "Starter");
    assert_eq!(join_path("", "Starter"), "Starter");
    assert_eq!(join_path("Boss", "Uber"), "Boss/Uber");
    assert!(has_separator("a/b"));
    assert!(!has_separator("ab"));
    assert_eq!(
        breadcrumbs("Boss/Old"),
        vec![
            ("Builds".to_owned(), String::new()),
            ("Boss".to_owned(), "Boss".to_owned()),
            ("Old".to_owned(), "Boss/Old".to_owned()),
        ]
    );
    assert_eq!(
        character_text(&build_entry(
            "A",
            Some(90),
            Some("Shadow"),
            Some("Assassin"),
            None
        )),
        "Level 90 Assassin"
    );
    assert_eq!(
        character_text(&build_entry("B", Some(5), Some("Shadow"), None, None)),
        "Level 5 Shadow"
    );
    assert_eq!(
        character_text(&build_entry("C", None, None, None, None)),
        "Level 1 ?"
    );
    assert_eq!(
        search_placeholder(Game::Poe1),
        "(e.g. class:assassin myfilename)"
    );
    assert_eq!(
        search_placeholder(Game::Poe2),
        "(e.g. class:invoker myfilename)"
    );
}

#[test]
fn visible_rows_sorts_folders_first_and_filters_recursively_with_class_prefix() {
    let list = SavedBuildList {
        folders: vec![
            folder_entry("Witch builds", Some(10)),
            folder_entry("Boss", Some(30)),
        ],
        builds: vec![
            build_entry(
                "Starter",
                Some(20),
                Some("Marauder"),
                Some("Juggernaut"),
                Some(100),
            ),
            build_entry(
                "Endgame",
                Some(95),
                Some("Shadow"),
                Some("Assassin"),
                Some(50),
            ),
            build_entry(
                "Boss/Uber",
                Some(100),
                Some("Witch"),
                Some("Occultist"),
                Some(200),
            ),
        ],
    };

    // Root without search shows only direct children, folders before builds.
    let root_rows = visible_rows(&list, &BuildQuery::default());
    let root_paths: Vec<&str> = root_rows.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(
        root_paths,
        vec!["Boss", "Witch builds", "Endgame", "Starter"]
    );

    // Sort by edited (newest first within kind).
    let edited = visible_rows(
        &list,
        &BuildQuery {
            sort: BuildSort::Edited,
            ..BuildQuery::default()
        },
    );
    let edited_paths: Vec<&str> = edited.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(
        edited_paths,
        vec!["Boss", "Witch builds", "Starter", "Endgame"]
    );

    // Sort by level (ascending).
    let by_level = visible_rows(
        &list,
        &BuildQuery {
            sort: BuildSort::Level,
            ..BuildQuery::default()
        },
    );
    let level_paths: Vec<&str> = by_level.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(
        level_paths,
        vec!["Boss", "Witch builds", "Starter", "Endgame"]
    );

    // Recursive search finds nested build and supports multi-word AND + folder prefix.
    let nested = visible_rows(
        &list,
        &BuildQuery {
            search: "boss/ uber".to_owned(),
            ..BuildQuery::default()
        },
    );
    assert_eq!(nested.len(), 1);
    assert_eq!(nested[0].path, "Boss/Uber");

    // `class:` matches class/ascendancy and folder names, not build names.
    let class_witch = visible_rows(
        &list,
        &BuildQuery {
            search: "class:witch".to_owned(),
            ..BuildQuery::default()
        },
    );
    let witch_paths: Vec<&str> = class_witch.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(witch_paths, vec!["Witch builds", "Boss/Uber"]);

    // A group of alternatives takes the field before it.
    let grouped = visible_rows(
        &list,
        &BuildQuery {
            search: "class:(templar|witch) -starter".to_owned(),
            ..BuildQuery::default()
        },
    );
    let grouped_paths: Vec<&str> = grouped.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(grouped_paths, witch_paths);

    // Bare `class:` matches everything and pairs with other terms.
    let bare_class = visible_rows(
        &list,
        &BuildQuery {
            search: "class: uber".to_owned(),
            ..BuildQuery::default()
        },
    );
    assert_eq!(bare_class.len(), 1);
    assert_eq!(bare_class[0].path, "Boss/Uber");
}

#[test]
fn the_game_filter_shows_the_builds_of_one_game_and_all_folders() {
    let list = SavedBuildList {
        folders: vec![folder_entry("Acts", None)],
        builds: vec![
            build_entry("One", None, None, None, None),
            SavedBuildEntry {
                game: Some(Game::Poe2),
                ..build_entry("Two", None, None, None, None)
            },
            SavedBuildEntry {
                game: None,
                ..build_entry("Not a build", None, None, None, None)
            },
        ],
    };
    let paths = |game: Option<Game>, search: &str| -> Vec<String> {
        let query = BuildQuery {
            game,
            search: search.to_owned(),
            ..BuildQuery::default()
        };
        visible_rows(&list, &query)
            .into_iter()
            .map(|row| row.path)
            .collect()
    };
    assert_eq!(paths(None, ""), ["Acts", "Not a build", "One", "Two"]);
    assert_eq!(paths(Some(Game::Poe1), ""), ["Acts", "One"]);
    assert_eq!(paths(Some(Game::Poe2), ""), ["Acts", "Two"]);
    assert_eq!(paths(Some(Game::Poe2), "o"), ["Two"]);
    assert_eq!(
        GAME_FILTERS.map(game_filter_label),
        ["All games", "PoE 1 builds", "PoE 2 builds"]
    );
    assert_eq!(
        [Some(Game::Poe1), Some(Game::Poe2), None].map(game_badge),
        ["PoE 1", "PoE 2", ""]
    );
}

#[test]
fn move_rules_and_destination_suffixes_match_upstream_rules() {
    let build = |p: &str| SelectedRow {
        kind: SavedKind::Build,
        path: p.to_owned(),
    };
    let folder = |p: &str| SelectedRow {
        kind: SavedKind::Folder,
        path: p.to_owned(),
    };

    assert!(can_move_to(&build("Acts/A"), ""));
    assert!(!can_move_to(&build("Acts/A"), "Acts"));
    assert!(!can_move_to(&folder("Acts"), "Acts"));
    assert!(!can_move_to(&folder("Acts"), "Acts/Boss"));
    assert!(can_move_to(&folder("Acts"), "ActsMore"));

    let list = SavedBuildList {
        folders: vec![
            folder_entry("Acts", None),
            folder_entry("Acts/Boss", None),
            folder_entry("Empty", None),
        ],
        builds: vec![
            build_entry("A", None, None, None, None),
            build_entry("Acts/A", None, None, None, None),
            build_entry("Acts/A[2]", None, None, None, None),
        ],
    };

    assert_eq!(destination_path(&list, &build("B/A"), ""), "A[2]");
    assert_eq!(destination_path(&list, &build("A"), "Acts"), "Acts/A[3]");
    assert_eq!(destination_path(&list, &build("A"), "Boss"), "Boss/A");
    assert_eq!(
        destination_path(&list, &folder("Acts"), "Boss"),
        "Boss/Acts"
    );

    assert!(is_empty_folder(&list, "Empty"));
    assert!(!is_empty_folder(&list, "Acts"));
    assert_eq!(target_folders(&list, &folder("Acts")), vec!["Empty"]);
}
