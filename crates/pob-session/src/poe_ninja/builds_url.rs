//! The URL of a poe.ninja builds search.

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use pob_core::Game;

/// The characters that a query value keeps unencoded: the unreserved characters of a URI
/// component, as JavaScript `encodeURIComponent` keeps them. poe.ninja makes its own links so.
const QUERY_VALUE: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')');

/// A search of the poe.ninja builds page. Each list is one query parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoeNinjaSearch {
    /// Game of the builds.
    pub game: Game,
    /// The league slug of poe.ninja, for example `settlers`.
    pub league: String,
    /// Ascendancy or base class names.
    pub classes: Vec<String>,
    /// The main skills. poe.ninja does not find support gems here.
    pub skills: Vec<String>,
    /// The skills that reserve Spirit (`PoE` 2).
    pub spirit_gems: Vec<String>,
    /// Gems that a build has in any role.
    pub any_gems: Vec<String>,
    /// The support gems that are linked to a skill.
    pub linked_supports: Vec<LinkedSupports>,
    /// Keystone names.
    pub keystones: Vec<String>,
    /// Unique item names.
    pub items: Vec<String>,
}

/// The support gems that a search wants linked to one skill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedSupports {
    /// The skill, which is also in [`PoeNinjaSearch::skills`] or [`PoeNinjaSearch::spirit_gems`].
    pub skill: String,
    /// Whether the skill is one of [`PoeNinjaSearch::spirit_gems`].
    pub is_spirit: bool,
    /// Support gem names, as poe.ninja names them.
    pub supports: Vec<String>,
}

impl LinkedSupports {
    /// The query parameter of the skill. poe.ninja has one for each skill.
    fn parameter(&self) -> String {
        let prefix = if self.is_spirit {
            "spiritlinkedgems"
        } else {
            "linkedgems"
        };
        format!("{prefix}-{}", encode(&self.skill))
    }
}

/// Why a search has no poe.ninja URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PoeNinjaUrlError {
    /// The league is empty or only white space.
    #[error("enter a league")]
    EmptyLeague,
}

impl PoeNinjaSearch {
    /// The poe.ninja builds page that shows the builds of the search. Empty parameters are left
    /// out.
    ///
    /// # Errors
    ///
    /// Returns [`PoeNinjaUrlError::EmptyLeague`] when the trimmed league is empty.
    pub fn url(&self) -> Result<String, PoeNinjaUrlError> {
        let league = self.league.trim();
        if league.is_empty() {
            return Err(PoeNinjaUrlError::EmptyLeague);
        }
        let page = match self.game {
            Game::Poe1 => "https://poe.ninja/poe1/builds/",
            Game::Poe2 => "https://poe.ninja/poe2/builds/",
        };
        let named = |name: &str, values| (name.to_owned(), values);
        let linked = self
            .linked_supports
            .iter()
            .map(|linked| (linked.parameter(), &linked.supports));
        let params: Vec<String> = [
            named("class", &self.classes),
            named("skills", &self.skills),
            named("spiritgems", &self.spirit_gems),
        ]
        .into_iter()
        .chain(linked)
        .chain([
            named("allskills", &self.any_gems),
            named("items", &self.items),
            named("keypassives", &self.keystones),
        ])
        .filter(|(_, values)| !values.is_empty())
        .map(|(name, values)| {
            let values: Vec<String> = values.iter().map(|value| encode(value)).collect();
            format!("{name}={}", values.join(","))
        })
        .collect();
        let page = format!("{page}{}", encode(league));
        if params.is_empty() {
            return Ok(page);
        }
        Ok(format!("{page}?{}", params.join("&")))
    }
}

fn encode(value: &str) -> String {
    utf8_percent_encode(value, QUERY_VALUE).to_string()
}
