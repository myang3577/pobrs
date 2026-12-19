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
    /// Active and support gem names, as poe.ninja names them.
    pub skills: Vec<String>,
    /// Keystone names.
    pub keystones: Vec<String>,
    /// Unique item names.
    pub items: Vec<String>,
}

/// Why a search has no poe.ninja URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PoeNinjaUrlError {
    /// The league is empty or only white space.
    #[error("enter a league")]
    EmptyLeague,
}

impl PoeNinjaSearch {
    /// The poe.ninja builds page that shows the builds of the search. The parameters are in the
    /// order of the poe.ninja URLs, and empty parameters are left out.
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
            Game::Poe1 => "https://poe.ninja/builds/",
            Game::Poe2 => "https://poe.ninja/poe2/builds/",
        };
        let mut url = format!("{page}{}", utf8_percent_encode(league, QUERY_VALUE));
        let params = [
            ("class", &self.classes),
            ("skills", &self.skills),
            ("items", &self.items),
            ("keystones", &self.keystones),
        ];
        let mut separator = '?';
        for (name, values) in params.into_iter().filter(|(_, values)| !values.is_empty()) {
            let encoded: Vec<String> = values
                .iter()
                .map(|value| utf8_percent_encode(value, QUERY_VALUE).to_string())
                .collect();
            url.push(separator);
            url.push_str(name);
            url.push('=');
            url.push_str(&encoded.join(","));
            separator = '&';
        }
        Ok(url)
    }
}
