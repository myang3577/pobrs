//! Pure filtering, sorting, path, and move rules for the `Saved builds` and `Save As` dialogs.

use std::cmp::Ordering;
use std::collections::HashSet;

use pob_build::{SavedBuildEntry, SavedBuildList, SavedKind};
use pob_core::Game;
use pob_session::settings::BuildSort;

/// Display name of the root saved-builds folder.
pub const BUILDS_FOLDER_NAME: &str = "Builds";

/// Validation hint shown whenever a build or folder name contains `/`.
pub const NAME_SEPARATOR_HINT: &str = "A name cannot contain /. Choose the folder in the list.";

/// Active folder, search query, game filter, and sort order of `Saved builds`.
#[derive(Debug, Clone, Default)]
pub struct BuildQuery {
    /// Open folder path (`""` for root `Builds`).
    pub folder: String,
    /// Raw search input.
    pub search: String,
    /// The game whose builds the list shows. `None` shows the builds of both games.
    pub game: Option<Game>,
    /// Active sort order.
    pub sort: BuildSort,
}

/// Game filters in the order of the filter list.
pub const GAME_FILTERS: [Option<Game>; 3] = [None, Some(Game::Poe1), Some(Game::Poe2)];

/// Label of a game filter in the filter list.
#[must_use]
pub const fn game_filter_label(game: Option<Game>) -> &'static str {
    match game {
        None => "All games",
        Some(Game::Poe1) => "PoE 1 builds",
        Some(Game::Poe2) => "PoE 2 builds",
    }
}

/// Badge of the game of a build in the list. Empty for a file that is not a build.
#[must_use]
pub const fn game_badge(game: Option<Game>) -> &'static str {
    match game {
        None => "",
        Some(Game::Poe1) => "PoE 1",
        Some(Game::Poe2) => "PoE 2",
    }
}

/// Selection identity of a row in the `Saved builds` list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedRow {
    /// Whether this entry is a build or a folder.
    pub kind: SavedKind,
    /// Full relative path (`"Boss/Uber"` or `"Boss"`).
    pub path: String,
}

/// One row displayed in the `Saved builds` list.
#[derive(Debug, Clone)]
pub struct BuildRowEntry {
    /// Folder or build.
    pub kind: SavedKind,
    /// Full relative path.
    pub path: String,
    /// Parent folder path (`""` at root).
    pub folder: String,
    /// Base filename or folder name.
    pub name: String,
    /// Last modification timestamp in Unix milliseconds, when available.
    pub modified: Option<u64>,
    /// Build metadata when `kind == SavedKind::Build`.
    pub build: Option<SavedBuildEntry>,
}

impl BuildRowEntry {
    /// Selection handle for this row.
    #[must_use]
    pub fn selection(&self) -> SelectedRow {
        SelectedRow {
            kind: self.kind,
            path: self.path.clone(),
        }
    }
}

/// Returns the parent folder of `path`, or `""` for a root-level entry.
#[must_use]
pub fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// Returns the final path segment (name without parent folders).
#[must_use]
pub fn name_of(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

/// Joins a folder path and a child name with `/`.
#[must_use]
pub fn join_path(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

/// Whether `name` contains a path separator (`/`).
#[must_use]
pub fn has_separator(name: &str) -> bool {
    name.contains('/')
}

/// Game-specific example placeholder for the Builds search input.
#[must_use]
pub const fn search_placeholder(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "(e.g. class:assassin myfilename)",
        Game::Poe2 => "(e.g. class:invoker myfilename)",
    }
}

/// Formats the right-hand character column for a build entry.
#[must_use]
pub fn character_text(build: &SavedBuildEntry) -> String {
    let level = build.level.unwrap_or(1);
    let class = build
        .ascend_class_name
        .as_deref()
        .or(build.class_name.as_deref())
        .unwrap_or("?");
    format!("Level {level} {class}")
}

/// Cumulative `(label, path)` breadcrumb segments for `folder`.
#[must_use]
pub fn breadcrumbs(folder: &str) -> Vec<(String, String)> {
    let mut crumbs = vec![(BUILDS_FOLDER_NAME.to_owned(), String::new())];
    let mut current = String::new();
    for segment in folder.split('/').filter(|s| !s.is_empty()) {
        current = join_path(&current, segment);
        crumbs.push((segment.to_owned(), current.clone()));
    }
    crumbs
}

/// Natural string comparator matching upstream `naturalSortCompare`.
///
/// Splits strings into alternating non-digit text and ASCII digit runs. When either remaining
/// suffix contains no digits, the whole remaining strings compare case-insensitively then
/// case-sensitively. Digit runs compare numerically first, then lexicographically (`"02" < "2"`).
#[must_use]
pub fn compare_natural(left: &str, right: &str) -> Ordering {
    let mut l_rest = left;
    let mut r_rest = right;
    loop {
        let (l_text, l_num, l_tail) = split_natural_chunk(l_rest);
        let (r_text, r_num, r_tail) = split_natural_chunk(r_rest);
        if l_num.is_empty() || r_num.is_empty() {
            return compare_case_last(l_rest, r_rest);
        }
        let ord = compare_case_last(l_text, r_text)
            .then_with(|| compare_digit_runs(l_num, r_num))
            .then_with(|| l_num.cmp(r_num));
        if ord != Ordering::Equal {
            return ord;
        }
        l_rest = l_tail;
        r_rest = r_tail;
    }
}

fn compare_case_last(left: &str, right: &str) -> Ordering {
    left.to_uppercase()
        .cmp(&right.to_uppercase())
        .then_with(|| left.cmp(right))
}

fn split_natural_chunk(input: &str) -> (&str, &str, &str) {
    let text_end = input
        .find(|c: char| c.is_ascii_digit())
        .unwrap_or(input.len());
    let text = &input[..text_end];
    let after_text = &input[text_end..];
    let num_end = after_text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(after_text.len());
    let num = &after_text[..num_end];
    let rest = &after_text[num_end..];
    (text, num, rest)
}

fn compare_digit_runs(left: &str, right: &str) -> Ordering {
    let l_trim = left.trim_start_matches('0');
    let r_trim = right.trim_start_matches('0');
    l_trim
        .len()
        .cmp(&r_trim.len())
        .then_with(|| l_trim.cmp(r_trim))
}

/// Filters and sorts `list` according to `query`.
#[must_use]
pub fn visible_rows(list: &SavedBuildList, query: &BuildQuery) -> Vec<BuildRowEntry> {
    let terms: Vec<String> = query
        .search
        .to_lowercase()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let below = join_path(&query.folder, "");

    let mut rows: Vec<BuildRowEntry> = list
        .folders
        .iter()
        .map(|entry| BuildRowEntry {
            kind: SavedKind::Folder,
            path: entry.path.clone(),
            folder: folder_of(&entry.path).to_owned(),
            name: name_of(&entry.path).to_owned(),
            modified: entry.modified,
            build: None,
        })
        .chain(list.builds.iter().map(|entry| BuildRowEntry {
            kind: SavedKind::Build,
            path: entry.path.clone(),
            folder: folder_of(&entry.path).to_owned(),
            name: name_of(&entry.path).to_owned(),
            modified: entry.modified,
            build: Some(entry.clone()),
        }))
        .filter(|row| {
            query.game.is_none()
                || row
                    .build
                    .as_ref()
                    .is_none_or(|build| build.game == query.game)
        })
        .filter(|row| {
            if terms.is_empty() {
                row.folder == query.folder
            } else {
                row.path.starts_with(&below) && terms.iter().all(|term| matches_term(row, term))
            }
        })
        .collect();

    rows.sort_by(|left, right| compare_rows(left, right, query.sort));
    rows
}

fn matches_term(row: &BuildRowEntry, term: &str) -> bool {
    if let Some(class_needle) = term.strip_prefix("class:") {
        if class_needle.is_empty() {
            return true;
        }
        let class_match = row
            .build
            .as_ref()
            .and_then(|b| b.class_name.as_deref())
            .is_some_and(|c| c.to_lowercase().contains(class_needle));
        let ascend_match = row
            .build
            .as_ref()
            .and_then(|b| b.ascend_class_name.as_deref())
            .is_some_and(|a| a.to_lowercase().contains(class_needle));
        let folder_match =
            row.kind == SavedKind::Folder && row.name.to_lowercase().contains(class_needle);
        return class_match || ascend_match || folder_match;
    }

    let folder_prefix = join_path(&row.folder, "");
    let candidates = [
        row.build.as_ref().and_then(|b| b.class_name.as_deref()),
        row.build
            .as_ref()
            .and_then(|b| b.ascend_class_name.as_deref()),
        Some(folder_prefix.as_str()),
        Some(row.name.as_str()),
    ];
    candidates
        .into_iter()
        .flatten()
        .any(|text| text.to_lowercase().contains(term))
}

fn compare_rows(left: &BuildRowEntry, right: &BuildRowEntry, sort: BuildSort) -> Ordering {
    if left.kind != right.kind {
        return match left.kind {
            SavedKind::Folder => Ordering::Less,
            SavedKind::Build => Ordering::Greater,
        };
    }

    let primary = match sort {
        BuildSort::Name => Ordering::Equal,
        BuildSort::Edited => right.modified.unwrap_or(0).cmp(&left.modified.unwrap_or(0)),
        BuildSort::Level => match (&left.build, &right.build) {
            (Some(l), Some(r)) => l.level.cmp(&r.level),
            _ => Ordering::Equal,
        },
        BuildSort::Class => match (&left.build, &right.build) {
            (Some(l), Some(r)) => l
                .class_name
                .cmp(&r.class_name)
                .then_with(|| l.ascend_class_name.cmp(&r.ascend_class_name)),
            _ => Ordering::Equal,
        },
    };
    primary.then_with(|| compare_natural(&left.path, &right.path))
}

/// Whether `entry` can be moved or copied directly into `target_folder`.
#[must_use]
pub fn can_move_to(entry: &SelectedRow, target_folder: &str) -> bool {
    if folder_of(&entry.path) == target_folder {
        return false;
    }
    match entry.kind {
        SavedKind::Build => true,
        SavedKind::Folder => !is_self_or_descendant(&entry.path, target_folder),
    }
}

/// Whether `folder` is `ancestor` or a subfolder under `ancestor`.
#[must_use]
pub fn is_self_or_descendant(ancestor: &str, folder: &str) -> bool {
    format!("{folder}/").starts_with(&format!("{ancestor}/"))
}

/// Computes the destination path when copying or moving `entry` into `target_folder`.
///
/// Colliding build names receive `[2]`, `[3]`, ... suffixes; folders keep their name without a
/// numeric suffix.
#[must_use]
pub fn destination_path(list: &SavedBuildList, entry: &SelectedRow, target_folder: &str) -> String {
    let base_name = name_of(&entry.path);
    let candidate = join_path(target_folder, base_name);
    if entry.kind == SavedKind::Folder {
        return candidate;
    }
    let taken: HashSet<&str> = list.builds.iter().map(|b| b.path.as_str()).collect();
    if !taken.contains(candidate.as_str()) {
        return candidate;
    }
    let mut suffix = 2_u32;
    loop {
        let next = join_path(target_folder, &format!("{base_name}[{suffix}]"));
        if !taken.contains(next.as_str()) {
            return next;
        }
        suffix = suffix.saturating_add(1);
    }
}

/// Whether `folder_path` contains no saved builds and no subfolders.
#[must_use]
pub fn is_empty_folder(list: &SavedBuildList, folder_path: &str) -> bool {
    let prefix = join_path(folder_path, "");
    let has_build = list.builds.iter().any(|b| b.path.starts_with(&prefix));
    let has_folder = list
        .folders
        .iter()
        .any(|f| f.path != folder_path && f.path.starts_with(&prefix));
    !has_build && !has_folder
}

/// Valid destination folder paths for renaming or copying `row` (excluding `""` root).
#[must_use]
pub fn target_folders(list: &SavedBuildList, row: &SelectedRow) -> Vec<String> {
    list.folders
        .iter()
        .filter(|folder| {
            row.kind == SavedKind::Build || !is_self_or_descendant(&row.path, &folder.path)
        })
        .map(|folder| folder.path.clone())
        .collect()
}
