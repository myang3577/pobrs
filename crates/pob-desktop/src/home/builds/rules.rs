//! Build-specific filtering, sorting, metadata formatting, and search rules for
//! [`super::BuildsHome`] and the saved-build picker of the Compare page.

use std::cmp::Ordering;

use pob_build::{SavedBuildEntry, SavedBuildList, SavedFolderEntry, SavedKind};
use pob_core::Game;
use pob_format::search::{LineTest, SearchQuery, SearchSyntax, Subject};
use pob_session::settings::BuildSort;
use rubigo::IconName;

use crate::header::game_metadata::game_label;
use crate::widgets::document_list::rules::{compare_natural, folder_of, join_path, name_of};
use crate::widgets::document_list::{DocumentListLabels, DocumentRow, EntryKind};

/// Display name of the root saved-builds folder.
pub const BUILDS_FOLDER_NAME: &str = "Builds";

/// Labels for the Builds page and read-only build pickers.
pub const BUILDS_LIST_LABELS: DocumentListLabels = DocumentListLabels {
    id_prefix: "builds",
    root_name: BUILDS_FOLDER_NAME,
    noun_singular: "build",
    noun_plural: "builds",
    noun_title: "Build",
    empty_library_help: "Paste a code above, or start a new build.",
    icon: IconName::FolderOpen,
    list_aria_label: "Saved builds list",
};

/// Converts a document list [`EntryKind`] back to a backend [`SavedKind`].
#[must_use]
pub const fn entry_kind_to_saved(kind: EntryKind) -> SavedKind {
    match kind {
        EntryKind::Document => SavedKind::Build,
        EntryKind::Folder => SavedKind::Folder,
    }
}

/// Open folder, search query, and sort order of the saved builds.
#[derive(Debug, Clone, Default)]
pub struct BuildQuery {
    /// Open folder path (`""` for root `Builds`).
    pub folder: String,
    /// Raw search input.
    pub search: String,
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

/// A saved build or folder that the search and the sort compare.
#[derive(Debug, Clone, Copy)]
pub struct BuildRow<'a> {
    /// Folder or document.
    pub kind: EntryKind,
    /// Full relative path.
    pub path: &'a str,
    /// Last modification timestamp in Unix milliseconds, when available.
    pub modified: Option<u64>,
    /// The build when `kind == EntryKind::Document`.
    pub build: Option<&'a SavedBuildEntry>,
}

impl<'a> BuildRow<'a> {
    fn of_folder(folder: &'a SavedFolderEntry) -> Self {
        Self {
            kind: EntryKind::Folder,
            path: &folder.path,
            modified: folder.modified,
            build: None,
        }
    }

    fn of_build(build: &'a SavedBuildEntry) -> Self {
        Self {
            kind: EntryKind::Document,
            path: &build.path,
            modified: build.modified,
            build: Some(build),
        }
    }

    /// The row of the read-only picker.
    #[must_use]
    pub fn to_document_row(&self) -> DocumentRow {
        DocumentRow {
            kind: self.kind,
            path: self.path.to_owned(),
            badge: self.build.and_then(|build| build.game).map(game_label),
            detail: self.build.map_or_default(character_text).into(),
        }
    }
}

/// Game-specific example placeholder for the Builds search input.
#[must_use]
pub const fn search_placeholder(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "(e.g. class:assassin myfilename)",
        Game::Poe2 => "(e.g. class:invoker myfilename)",
    }
}

/// The class or ascendancy of a build.
fn class_label(build: &SavedBuildEntry) -> Option<&str> {
    build
        .ascend_class_name
        .as_deref()
        .or(build.class_name.as_deref())
}

/// Formats the right-hand character column for a build entry.
#[must_use]
pub fn character_text(build: &SavedBuildEntry) -> String {
    let level = build.level.unwrap_or(1);
    let class = class_label(build).unwrap_or("?");
    format!("Level {level} {class}")
}

/// The text of a card after the game of the build, such as `level 98 Deadeye`.
#[must_use]
pub fn card_detail(build: &SavedBuildEntry) -> String {
    if build.game.is_none() {
        return "Not a Path of Building file".to_owned();
    }
    let level = build.level.unwrap_or(1);
    match class_label(build) {
        Some(class) => format!("level {level} {class}"),
        None => format!("level {level}"),
    }
}

/// The folders and builds that a picker shows: the direct entries of the open folder, or with a
/// search each match below it. Folders come first.
#[must_use]
pub fn picker_rows<'a>(list: &'a SavedBuildList, query: &BuildQuery) -> Vec<BuildRow<'a>> {
    let search = SearchQuery::parse_with(&query.search, &SEARCH_SYNTAX);
    let below = join_path(&query.folder, "");
    let folders = list.folders.iter().map(BuildRow::of_folder);
    let mut rows: Vec<BuildRow<'_>> = folders
        .chain(list.builds.iter().map(BuildRow::of_build))
        .filter(|row| {
            if search.is_empty() {
                folder_of(row.path) == query.folder
            } else {
                row.path.starts_with(&below) && search.matches(row)
            }
        })
        .collect();
    rows.sort_by(|left, right| {
        let folders_first = |row: &BuildRow<'_>| row.kind == EntryKind::Document;
        folders_first(left)
            .cmp(&folders_first(right))
            .then_with(|| compare_by(left, right, query.sort))
            .then_with(|| compare_natural(left.path, right.path))
    });
    rows
}

/// The builds in the open folder and below it that match the search and the `game`, as indexes in
/// `list`. Builds that are equal in the sort order keep the order of `list`.
#[must_use]
pub fn visible_builds(list: &SavedBuildList, query: &BuildQuery, game: Option<Game>) -> Vec<usize> {
    let search = SearchQuery::parse_with(&query.search, &SEARCH_SYNTAX);
    let below = join_path(&query.folder, "");
    let mut builds: Vec<(usize, BuildRow<'_>)> = list
        .builds
        .iter()
        .map(BuildRow::of_build)
        .enumerate()
        .filter(|(index, row)| {
            (game.is_none() || list.builds[*index].game == game)
                && row.path.starts_with(&below)
                && (search.is_empty() || search.matches(row))
        })
        .collect();
    builds.sort_by(|(_, left), (_, right)| compare_by(left, right, query.sort));
    builds.into_iter().map(|(index, _)| index).collect()
}

/// The fields of the build search: `class:` matches the class, the ascendancy, or a folder name.
const SEARCH_SYNTAX: SearchSyntax = SearchSyntax {
    fields: &["class"],
    flags: &[],
};

impl Subject for BuildRow<'_> {
    fn any_line(&self, field: Option<&'static str>, test: &LineTest) -> bool {
        let class = self.build.and_then(|b| b.class_name.as_deref());
        let ascendancy = self.build.and_then(|b| b.ascend_class_name.as_deref());
        let matches = |text: Option<&str>| text.is_some_and(|text| test.matches(text));
        let name = name_of(self.path);
        if field.is_some() {
            let folder = (self.kind == EntryKind::Folder).then_some(name);
            return matches(class) || matches(ascendancy) || matches(folder);
        }
        let folder_prefix = join_path(folder_of(self.path), "");
        matches(class)
            || matches(ascendancy)
            || matches(Some(&folder_prefix))
            || matches(Some(name))
    }
}

/// Compares two rows by `sort`, without their names.
fn compare_by(left: &BuildRow<'_>, right: &BuildRow<'_>, sort: BuildSort) -> Ordering {
    match sort {
        BuildSort::Name => Ordering::Equal,
        BuildSort::Edited => right.modified.unwrap_or(0).cmp(&left.modified.unwrap_or(0)),
        BuildSort::Level => match (left.build, right.build) {
            (Some(l), Some(r)) => l.level.cmp(&r.level),
            _ => Ordering::Equal,
        },
        BuildSort::Class => match (left.build, right.build) {
            (Some(l), Some(r)) => l
                .class_name
                .cmp(&r.class_name)
                .then_with(|| l.ascend_class_name.cmp(&r.ascend_class_name)),
            _ => Ordering::Equal,
        },
    }
}
