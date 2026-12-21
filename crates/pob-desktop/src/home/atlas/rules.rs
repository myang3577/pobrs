//! The rows of the Atlas home list: the folders and saved atlas trees of the open folder or of
//! the search, with their tree, points, and time of change.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use pob_build::atlas::AtlasVariant;
use pob_format::search::{LineTest, SearchQuery, SearchSyntax, Subject};
use pob_session::library::{SavedAtlasEntry, SavedAtlasList};

use crate::atlas::labels::tree_label;
use crate::widgets::document_list::rules::{compare_natural, folder_of, join_path, name_of};
use crate::widgets::document_list::{DocumentListLabels, DocumentRow, EntryKind, ListColumn};

/// The display name of the root folder of the saved atlas trees.
pub const ATLAS_FOLDER_NAME: &str = "Atlas trees";

/// The wording and columns of the Atlas home list.
pub const ATLAS_LIST_LABELS: DocumentListLabels = DocumentListLabels {
    id_prefix: "atlas",
    root_name: ATLAS_FOLDER_NAME,
    noun_singular: "atlas tree",
    noun_title: "Atlas Tree",
    empty_text: "No saved atlas trees.",
    list_aria_label: "Saved atlas trees list",
    columns: &[
        ListColumn {
            title: "Tree",
            width: 110.,
        },
        ListColumn {
            title: "Points",
            width: 80.,
        },
        ListColumn {
            title: "Modified",
            width: 130.,
        },
    ],
};

/// The search of the Atlas home list has no fields: it matches the name and the folder.
const SEARCH_SYNTAX: SearchSyntax = SearchSyntax {
    fields: &[],
    flags: &[],
};

/// The time of a change in `zone`, such as `2026-12-20 14:05`.
#[must_use]
pub fn modified_label(modified: Option<u64>, zone: &TimeZone) -> String {
    modified
        .and_then(|ms| i64::try_from(ms).ok())
        .and_then(|ms| Timestamp::from_millisecond(ms).ok())
        .map_or_default(|time| {
            time.to_zoned_datetime(zone.clone())
                .strftime("%Y-%m-%d %H:%M")
                .to_string()
        })
}

/// The list row of a folder or saved atlas tree.
struct AtlasRow<'a> {
    kind: EntryKind,
    path: &'a str,
    tree: Option<&'a SavedAtlasEntry>,
}

impl Subject for AtlasRow<'_> {
    fn any_line(&self, _: Option<&'static str>, test: &LineTest) -> bool {
        test.matches(name_of(self.path)) || test.matches(&join_path(folder_of(self.path), ""))
    }
}

impl AtlasRow<'_> {
    /// The row that the list widget shows, with the times in `zone`.
    fn to_document_row(
        &self,
        budget: &impl Fn(&str, AtlasVariant) -> Option<usize>,
        zone: &TimeZone,
    ) -> DocumentRow {
        let details = self.tree.map_or_default(|tree| {
            let (version, budget) = match (&tree.tree_version, tree.variant) {
                (Some(version), Some(variant)) => {
                    (tree_label(version, variant), budget(version, variant))
                }
                _ => ("?".to_owned(), None),
            };
            let points = match (tree.allocated_points, budget) {
                (Some(used), Some(budget)) => format!("{used} / {budget}"),
                (Some(used), None) => used.to_string(),
                (None, _) => "?".to_owned(),
            };
            vec![
                version.into(),
                points.into(),
                modified_label(tree.modified, zone).into(),
            ]
        });
        DocumentRow {
            kind: self.kind,
            path: self.path.to_owned(),
            badge: None,
            details,
        }
    }
}

/// The rows of `folder`, or with a `search` the matching rows below `folder`: folders first,
/// then the atlas trees, each in natural order. `budget` gives the point budget of a tree version
/// and variant.
#[must_use]
pub fn atlas_rows(
    list: &SavedAtlasList,
    folder: &str,
    search: &str,
    budget: impl Fn(&str, AtlasVariant) -> Option<usize>,
    zone: &TimeZone,
) -> Vec<DocumentRow> {
    let query = SearchQuery::parse_with(search, &SEARCH_SYNTAX);
    let below = join_path(folder, "");
    let folders = list.folders.iter().map(|entry| AtlasRow {
        kind: EntryKind::Folder,
        path: &entry.path,
        tree: None,
    });
    let trees = list.trees.iter().map(|tree| AtlasRow {
        kind: EntryKind::Document,
        path: &tree.path,
        tree: Some(tree),
    });
    let mut rows: Vec<AtlasRow<'_>> = folders
        .chain(trees)
        .filter(|row| {
            if query.is_empty() {
                folder_of(row.path) == folder
            } else {
                row.path.starts_with(&below) && query.matches(row)
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        (a.kind == EntryKind::Document)
            .cmp(&(b.kind == EntryKind::Document))
            .then_with(|| compare_natural(a.path, b.path))
    });
    rows.iter()
        .map(|row| row.to_document_row(&budget, zone))
        .collect()
}

#[cfg(test)]
mod tests {
    use jiff::tz::TimeZone;
    use pob_build::SavedFolderEntry;
    use pob_build::atlas::AtlasVariant;
    use pob_core::Game;
    use pob_session::library::{SavedAtlasEntry, SavedAtlasList};

    use super::{atlas_rows, modified_label};
    use crate::widgets::document_list::EntryKind;

    fn tree(path: &str, variant: AtlasVariant, points: usize) -> SavedAtlasEntry {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        SavedAtlasEntry {
            path: path.to_owned(),
            name: name.to_owned(),
            folder: folder.to_owned(),
            modified: Some(1_766_239_500_000),
            game: Some(Game::Poe1),
            tree_version: Some("3_30".to_owned()),
            variant: Some(variant),
            allocated_points: Some(points),
            active_nodes: None,
        }
    }

    fn list() -> SavedAtlasList {
        SavedAtlasList {
            trees: vec![
                tree("Mapping 10", AtlasVariant::Standard, 88),
                tree("Mapping 9", AtlasVariant::Ruthless, 12),
                tree("League/Bossing", AtlasVariant::Standard, 150),
            ],
            folders: vec![SavedFolderEntry {
                path: "League".to_owned(),
                modified: None,
            }],
        }
    }

    #[test]
    fn rows_list_folders_first_in_natural_order_with_tree_points_and_time() {
        let rows = atlas_rows(&list(), "", "", |_, _| Some(150), &TimeZone::UTC);
        let paths: Vec<&str> = rows.iter().map(|row| row.path.as_str()).collect();
        assert_eq!(paths, ["League", "Mapping 9", "Mapping 10"]);
        assert_eq!(rows[0].kind, EntryKind::Folder);
        assert_eq!(rows[0].details, [] as [gpui::SharedString; 0]);
        let details: Vec<&str> = rows[1].details.iter().map(AsRef::as_ref).collect();
        assert_eq!(details, ["3.30 Ruthless", "12 / 150", "2025-12-20 14:05"]);
    }

    #[test]
    fn search_matches_names_and_folders_below_the_open_folder() {
        let rows = atlas_rows(&list(), "", "boss", |_, _| Some(150), &TimeZone::UTC);
        let paths: Vec<&str> = rows.iter().map(|row| row.path.as_str()).collect();
        assert_eq!(paths, ["League/Bossing"]);
        let rows = atlas_rows(&list(), "League", "map", |_, _| Some(150), &TimeZone::UTC);
        assert!(rows.is_empty());
        assert_eq!(modified_label(None, &TimeZone::UTC), "");
    }
}
