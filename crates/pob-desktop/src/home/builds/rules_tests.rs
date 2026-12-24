//! Unit tests for the filters, the `class:` search, the sort, and the labels of saved builds.

use pob_build::{SavedBuildEntry, SavedBuildList, SavedFolderEntry};
use pob_core::Game;
use pob_session::settings::BuildSort;

use super::rules::{
    BuildQuery, BuildRow, GAME_FILTERS, card_detail, character_text, game_filter_label,
    picker_rows, search_placeholder, visible_builds,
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
fn character_text_and_search_placeholders_match_game_rules() {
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
        card_detail(&build_entry(
            "A",
            Some(98),
            Some("Ranger"),
            Some("Deadeye"),
            None
        )),
        "level 98 Deadeye"
    );
    assert_eq!(
        card_detail(&build_entry("C", None, None, None, None)),
        "level 1"
    );
    let not_a_build = SavedBuildEntry {
        game: None,
        ..build_entry("D", None, None, None, None)
    };
    assert_eq!(card_detail(&not_a_build), "Not a Path of Building file");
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
fn the_picker_shows_folders_first_and_searches_below_the_folder_with_class_prefix() {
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
    let root_rows = picker_rows(&list, &BuildQuery::default());
    let root_paths: Vec<&str> = root_rows.iter().map(|r| r.path).collect();
    assert_eq!(
        root_paths,
        vec!["Boss", "Witch builds", "Endgame", "Starter"]
    );

    // Sort by edited (newest first within kind).
    let edited = picker_rows(
        &list,
        &BuildQuery {
            sort: BuildSort::Edited,
            ..BuildQuery::default()
        },
    );
    let edited_paths: Vec<&str> = edited.iter().map(|r| r.path).collect();
    assert_eq!(
        edited_paths,
        vec!["Boss", "Witch builds", "Starter", "Endgame"]
    );

    // Sort by level (ascending).
    let by_level = picker_rows(
        &list,
        &BuildQuery {
            sort: BuildSort::Level,
            ..BuildQuery::default()
        },
    );
    let level_paths: Vec<&str> = by_level.iter().map(|r| r.path).collect();
    assert_eq!(
        level_paths,
        vec!["Boss", "Witch builds", "Starter", "Endgame"]
    );

    // Recursive search finds nested build and supports multi-word AND + folder prefix.
    let nested = picker_rows(
        &list,
        &BuildQuery {
            search: "boss/ uber".to_owned(),
            ..BuildQuery::default()
        },
    );
    assert_eq!(nested.len(), 1);
    assert_eq!(nested[0].path, "Boss/Uber");

    // `class:` matches class/ascendancy and folder names, not build names.
    let class_witch = picker_rows(
        &list,
        &BuildQuery {
            search: "class:witch".to_owned(),
            ..BuildQuery::default()
        },
    );
    let witch_paths: Vec<&str> = class_witch.iter().map(|r| r.path).collect();
    assert_eq!(witch_paths, vec!["Witch builds", "Boss/Uber"]);

    // A group of alternatives takes the field before it.
    let grouped = picker_rows(
        &list,
        &BuildQuery {
            search: "class:(templar|witch) -starter".to_owned(),
            ..BuildQuery::default()
        },
    );
    let grouped_paths: Vec<&str> = grouped.iter().map(|r| r.path).collect();
    assert_eq!(grouped_paths, witch_paths);

    // Bare `class:` matches everything and pairs with other terms.
    let bare_class = picker_rows(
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
fn the_picker_shows_the_game_of_a_build() {
    let list = SavedBuildList {
        folders: vec![folder_entry("Acts", None)],
        builds: vec![
            build_entry("One", None, None, None, None),
            SavedBuildEntry {
                game: None,
                ..build_entry("Two", None, None, None, None)
            },
        ],
    };
    let badges: Vec<_> = picker_rows(&list, &BuildQuery::default())
        .iter()
        .map(|row| BuildRow::to_document_row(row).badge)
        .collect();
    assert_eq!(badges, [None, Some("PoE 1"), None]);
}

/// The paths of the builds that the page shows for `query` and `game`.
fn page_paths<'a>(
    list: &'a SavedBuildList,
    query: &BuildQuery,
    game: Option<Game>,
) -> Vec<&'a str> {
    visible_builds(list, query, game)
        .into_iter()
        .map(|index| list.builds[index].path.as_str())
        .collect()
}

#[test]
fn a_folder_of_the_page_shows_the_builds_in_it_and_below_it() {
    let list = SavedBuildList {
        folders: vec![folder_entry("Boss", None), folder_entry("Boss/Old", None)],
        builds: vec![
            build_entry("Boss/Old/Uber", Some(90), Some("Witch"), None, Some(10)),
            build_entry("Boss/Pinnacle", Some(80), Some("Duelist"), None, Some(30)),
            build_entry("Bossless", Some(70), Some("Witch"), None, Some(20)),
        ],
    };
    let query = |folder: &str, search: &str, sort: BuildSort| BuildQuery {
        folder: folder.to_owned(),
        search: search.to_owned(),
        sort,
    };
    let paths = |folder: &str, search: &str, sort: BuildSort| {
        page_paths(&list, &query(folder, search, sort), None)
    };
    assert_eq!(
        paths("", "", BuildSort::Name),
        ["Boss/Old/Uber", "Boss/Pinnacle", "Bossless"]
    );
    assert_eq!(
        paths("Boss", "", BuildSort::Name),
        ["Boss/Old/Uber", "Boss/Pinnacle"]
    );
    assert_eq!(paths("Boss/Old", "", BuildSort::Name), ["Boss/Old/Uber"]);
    assert_eq!(
        paths("", "", BuildSort::Edited),
        ["Boss/Pinnacle", "Bossless", "Boss/Old/Uber"]
    );
    assert_eq!(
        paths("", "", BuildSort::Level),
        ["Bossless", "Boss/Pinnacle", "Boss/Old/Uber"]
    );
    assert_eq!(
        paths("", "class:witch", BuildSort::Class),
        ["Boss/Old/Uber", "Bossless"]
    );
    assert_eq!(
        paths("Boss", "class:witch", BuildSort::Name),
        ["Boss/Old/Uber"]
    );
}

#[test]
fn the_game_filter_shows_the_builds_of_one_game() {
    let list = SavedBuildList {
        folders: Vec::new(),
        builds: vec![
            SavedBuildEntry {
                game: None,
                ..build_entry("Not a build", None, None, None, None)
            },
            build_entry("One", None, None, None, None),
            SavedBuildEntry {
                game: Some(Game::Poe2),
                ..build_entry("Two", None, None, None, None)
            },
        ],
    };
    let paths = |game| page_paths(&list, &BuildQuery::default(), game);
    assert_eq!(paths(None), ["Not a build", "One", "Two"]);
    assert_eq!(paths(Some(Game::Poe1)), ["One"]);
    assert_eq!(paths(Some(Game::Poe2)), ["Two"]);
    assert_eq!(
        GAME_FILTERS.map(game_filter_label),
        ["All games", "PoE 1 builds", "PoE 2 builds"]
    );
}
