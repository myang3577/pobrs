//! Links to the build pages of Mobalytics. The site has no raw build codes: its API gives the data
//! of a page.

use pob_core::Game;

/// Name that the user sees.
pub(super) const LABEL: &str = "Mobalytics";

/// A build page of Mobalytics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MobalyticsPage {
    /// Game of the build.
    pub game: Game,
    /// The last part of the page address. It has only letters, digits, `-`, and `_`.
    pub slug: String,
}

impl MobalyticsPage {
    /// The page of a link such as `https://mobalytics.gg/poe-2/builds/<slug>`.
    pub(super) fn from_link(host: &str, path: &str) -> Option<Self> {
        if !matches!(host, "mobalytics.gg" | "www.mobalytics.gg") {
            return None;
        }
        let (game, slug) = [(Game::Poe1, "poe/builds/"), (Game::Poe2, "poe-2/builds/")]
            .into_iter()
            .find_map(|(game, prefix)| Some((game, path.strip_prefix(prefix)?)))?;
        let is_slug = !slug.is_empty()
            && slug
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
        is_slug.then(|| Self {
            game,
            slug: slug.to_owned(),
        })
    }
}
