//! The saved atlas trees of the Atlas home page: the filter by folder, search, and game, and the
//! text of a card.

use pob_build::atlas::planner::AtlasPoints;
use pob_core::Game;
use pob_format::search::{LineTest, SearchQuery, SearchSyntax, Subject};
use pob_session::library::{SavedAtlasEntry, SavedAtlasList};
use rubigo::IconName;

use crate::atlas::labels::{points_label, tree_label};
use crate::widgets::document_list::DocumentListLabels;
use crate::widgets::document_list::rules::join_path;

/// The display name of the root folder of the saved atlas trees.
pub const ATLAS_FOLDER_NAME: &str = "Atlas trees";

/// Label of a game filter option in the Atlas home filter list.
#[must_use]
pub const fn atlas_game_filter_label(game: Option<Game>) -> &'static str {
    match game {
        None => "All games",
        Some(Game::Poe1) => "PoE 1 trees",
        Some(Game::Poe2) => "PoE 2 trees",
    }
}

/// The wording of the Atlas home page.
pub const ATLAS_LIST_LABELS: DocumentListLabels = DocumentListLabels {
    id_prefix: "atlas",
    root_name: ATLAS_FOLDER_NAME,
    noun_singular: "atlas tree",
    noun_plural: "atlas trees",
    noun_title: "Atlas Tree",
    empty_library_help: "Paste a link or a code above, or start a new atlas tree.",
    icon: IconName::Compass,
    list_aria_label: "Saved atlas trees list",
};

/// The search of the Atlas home list has no fields: it matches the name and the folder.
const SEARCH_SYNTAX: SearchSyntax = SearchSyntax {
    fields: &[],
    flags: &[],
};

/// A saved atlas tree that the search tests.
struct SavedTree<'a>(&'a SavedAtlasEntry);

impl Subject for SavedTree<'_> {
    fn any_line(&self, _: Option<&'static str>, test: &LineTest) -> bool {
        test.matches(&self.0.name) || test.matches(&join_path(&self.0.folder, ""))
    }
}

/// The atlas trees in `folder` and below it that match the `search` and the `game`, as indexes in
/// `list`.
#[must_use]
pub fn visible_trees(
    list: &SavedAtlasList,
    folder: &str,
    search: &str,
    game: Option<Game>,
) -> Vec<usize> {
    let search = SearchQuery::parse_with(search, &SEARCH_SYNTAX);
    let below = join_path(folder, "");
    list.trees
        .iter()
        .enumerate()
        .filter(|(_, tree)| game.is_none() || tree.game == game)
        .filter(|(_, tree)| tree.path.starts_with(&below))
        .filter(|(_, tree)| search.is_empty() || search.matches(&SavedTree(tree)))
        .map(|(index, _)| index)
        .collect()
}

/// The text of a card after the game of the atlas tree, such as `3.30, 88 / 150 points`. `points`
/// needs the game data; without it, the text has only the used points.
#[must_use]
pub fn card_detail(tree: &SavedAtlasEntry, points: Option<AtlasPoints>) -> String {
    let (Some(version), Some(variant)) = (&tree.tree_version, tree.variant) else {
        return "Not an atlas tree file".to_owned();
    };
    let points = match (points, tree.allocated_points) {
        (Some(points), _) => points_label(points),
        (None, Some(used)) => used.to_string(),
        (None, None) => "?".to_owned(),
    };
    format!("{}, {points} points", tree_label(version, variant))
}

#[cfg(test)]
mod tests {
    use pob_build::SavedFolderEntry;
    use pob_build::atlas::AtlasVariant;
    use pob_build::atlas::planner::AtlasPoints;
    use pob_core::Game;
    use pob_session::library::{SavedAtlasEntry, SavedAtlasList};

    use super::{card_detail, visible_trees};

    fn tree(
        path: &str,
        game: Game,
        version: &str,
        variant: AtlasVariant,
        points: usize,
    ) -> SavedAtlasEntry {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        SavedAtlasEntry {
            path: path.to_owned(),
            name: name.to_owned(),
            folder: folder.to_owned(),
            modified: Some(1_766_239_500_000),
            game: Some(game),
            tree_version: Some(version.to_owned()),
            variant: Some(variant),
            allocated_points: Some(points),
            active_nodes: None,
        }
    }

    fn list() -> SavedAtlasList {
        SavedAtlasList {
            trees: vec![
                tree("Mapping 9", Game::Poe1, "3_30", AtlasVariant::Ruthless, 12),
                tree("Mapping 10", Game::Poe1, "3_30", AtlasVariant::Standard, 88),
                tree(
                    "Waystone push",
                    Game::Poe2,
                    "1_0",
                    AtlasVariant::Standard,
                    81,
                ),
                tree(
                    "League/Bossing",
                    Game::Poe1,
                    "3_30",
                    AtlasVariant::Standard,
                    150,
                ),
            ],
            folders: vec![SavedFolderEntry {
                path: "League".to_owned(),
                modified: None,
            }],
        }
    }

    fn paths(folder: &str, search: &str, game: Option<Game>) -> Vec<String> {
        let list = list();
        visible_trees(&list, folder, search, game)
            .into_iter()
            .map(|index| list.trees[index].path.clone())
            .collect()
    }

    #[test]
    fn a_folder_shows_the_trees_in_it_and_below_it() {
        assert_eq!(
            paths("", "", None),
            ["Mapping 9", "Mapping 10", "Waystone push", "League/Bossing"]
        );
        assert_eq!(paths("League", "", None), ["League/Bossing"]);
        assert_eq!(paths("", "", Some(Game::Poe2)), ["Waystone push"]);
    }

    #[test]
    fn the_search_matches_names_and_folders_below_the_open_folder() {
        assert_eq!(paths("", "boss", None), ["League/Bossing"]);
        assert_eq!(paths("", "league/", None), ["League/Bossing"]);
        assert_eq!(paths("League", "map", None), [] as [String; 0]);
    }

    #[test]
    fn a_card_shows_the_tree_and_the_points() {
        let trees = list().trees;
        let points = AtlasPoints {
            used: 12,
            budget: 150,
        };
        assert_eq!(
            card_detail(&trees[0], Some(points)),
            "3.30 Ruthless, 12 / 150 points"
        );
        assert_eq!(card_detail(&trees[2], None), "1.0, 81 points");
        let unreadable = SavedAtlasEntry {
            game: None,
            tree_version: None,
            variant: None,
            allocated_points: None,
            ..trees[0].clone()
        };
        assert_eq!(card_detail(&unreadable, None), "Not an atlas tree file");
    }
}
