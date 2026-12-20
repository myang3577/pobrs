//! Build-specific filtering, sorting, metadata formatting, and search rules for
//! [`super::BuildsHome`] and the Compare tab's saved-build picker.

use std::cmp::Ordering;

use pob_build::{SavedBuildEntry, SavedBuildList, SavedKind};
use pob_core::Game;
use pob_format::search::{LineTest, SearchQuery, SearchSyntax, Subject};
use pob_session::settings::BuildSort;

use crate::widgets::document_list::rules::{compare_natural, folder_of, join_path, name_of};
use crate::widgets::document_list::{DocumentListLabels, DocumentRow, EntryId, EntryKind};

/// Display name of the root saved-builds folder.
pub const BUILDS_FOLDER_NAME: &str = "Builds";

/// Labels for the Builds document list and read-only build pickers.
pub const BUILDS_LIST_LABELS: DocumentListLabels = DocumentListLabels {
    id_prefix: "builds",
    root_name: BUILDS_FOLDER_NAME,
    noun_singular: "build",
    noun_title: "Build",
    empty_text: "No saved builds.",
    list_aria_label: "Saved builds list",
};

/// Converts a backend [`SavedKind`] to a document list [`EntryKind`].
#[must_use]
pub const fn saved_kind_to_entry(kind: SavedKind) -> EntryKind {
    match kind {
        SavedKind::Build => EntryKind::Document,
        SavedKind::Folder => EntryKind::Folder,
    }
}

/// Converts a document list [`EntryKind`] back to a backend [`SavedKind`].
#[must_use]
pub const fn entry_kind_to_saved(kind: EntryKind) -> SavedKind {
    match kind {
        EntryKind::Document => SavedKind::Build,
        EntryKind::Folder => SavedKind::Folder,
    }
}

/// Active folder, search query, game filter, and sort order of the Builds list.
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

/// One row computed for the Builds list.
#[derive(Debug, Clone)]
pub struct BuildRowEntry {
    /// Folder or document.
    pub kind: EntryKind,
    /// Full relative path.
    pub path: String,
    /// Parent folder path (`""` at root).
    pub folder: String,
    /// Base filename or folder name.
    pub name: String,
    /// Last modification timestamp in Unix milliseconds, when available.
    pub modified: Option<u64>,
    /// Build metadata when `kind == EntryKind::Document`.
    pub build: Option<SavedBuildEntry>,
}

impl BuildRowEntry {
    /// Selection handle for this row.
    #[must_use]
    pub fn id(&self) -> EntryId {
        EntryId {
            kind: self.kind,
            path: self.path.clone(),
        }
    }

    /// Converts this build row into a generic [`DocumentRow`] for the shared list widget.
    #[must_use]
    pub fn to_document_row(&self) -> DocumentRow {
        let badge = game_badge(self.build.as_ref().and_then(|build| build.game));
        let detail = self.build.as_ref().map_or_default(character_text);
        DocumentRow {
            kind: self.kind,
            path: self.path.clone(),
            folder: self.folder.clone(),
            name: self.name.clone(),
            badge: (!badge.is_empty()).then(|| badge.into()),
            detail: detail.into(),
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

/// Filters and sorts `list` according to `query`.
#[must_use]
pub fn visible_rows(list: &SavedBuildList, query: &BuildQuery) -> Vec<BuildRowEntry> {
    let search = SearchQuery::parse_with(&query.search, &SEARCH_SYNTAX);
    let below = join_path(&query.folder, "");

    let mut rows: Vec<BuildRowEntry> = list
        .folders
        .iter()
        .map(|entry| BuildRowEntry {
            kind: EntryKind::Folder,
            path: entry.path.clone(),
            folder: folder_of(&entry.path).to_owned(),
            name: name_of(&entry.path).to_owned(),
            modified: entry.modified,
            build: None,
        })
        .chain(list.builds.iter().map(|entry| BuildRowEntry {
            kind: EntryKind::Document,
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
            if search.is_empty() {
                row.folder == query.folder
            } else {
                row.path.starts_with(&below) && search.matches(row)
            }
        })
        .collect();

    rows.sort_by(|left, right| compare_rows(left, right, query.sort));
    rows
}

/// The fields of the build search: `class:` matches the class, the ascendancy, or a folder name.
const SEARCH_SYNTAX: SearchSyntax = SearchSyntax {
    fields: &["class"],
    flags: &[],
};

impl Subject for BuildRowEntry {
    fn any_line(&self, field: Option<&'static str>, test: &LineTest) -> bool {
        let build = self.build.as_ref();
        let class = build.and_then(|b| b.class_name.as_deref());
        let ascendancy = build.and_then(|b| b.ascend_class_name.as_deref());
        let matches = |text: Option<&str>| text.is_some_and(|text| test.matches(text));
        if field.is_some() {
            let folder = (self.kind == EntryKind::Folder).then_some(self.name.as_str());
            return matches(class) || matches(ascendancy) || matches(folder);
        }
        let folder_prefix = join_path(&self.folder, "");
        matches(class)
            || matches(ascendancy)
            || matches(Some(&folder_prefix))
            || matches(Some(&self.name))
    }
}

fn compare_rows(left: &BuildRowEntry, right: &BuildRowEntry, sort: BuildSort) -> Ordering {
    if left.kind != right.kind {
        return match left.kind {
            EntryKind::Folder => Ordering::Less,
            EntryKind::Document => Ordering::Greater,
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
