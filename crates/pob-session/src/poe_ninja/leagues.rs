//! The public build leagues of poe.ninja, from its index state. The request is a public GET that
//! holds nothing about the user or the build.

use pob_core::Game;
use serde::Deserialize;

use crate::import::TransferError;
use crate::import::transport::{Request, TIME_LIMIT, https_request, read_text};

/// A build league of poe.ninja.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildLeague {
    /// The name that the app shows, for example `Hardcore Covens`.
    pub display_name: String,
    /// The league of the search URL, for example `covenshc`.
    pub slug: String,
}

impl BuildLeague {
    /// A league named `display_name` with the URL league `slug`.
    #[must_use]
    pub fn new(display_name: &str, slug: &str) -> Self {
        Self {
            display_name: display_name.to_owned(),
            slug: slug.to_owned(),
        }
    }

    /// The leagues for when the league list of poe.ninja did not load: only Standard, the one
    /// permanent build league of poe.ninja in both games.
    #[must_use]
    pub fn fallback() -> Vec<Self> {
        vec![Self::new("Standard", "standard")]
    }
}

/// Why the league list of poe.ninja did not load.
#[derive(Debug, thiserror::Error)]
pub enum BuildLeaguesError {
    /// The request failed.
    #[error("couldn't load leagues from poe.ninja: {0}")]
    Transfer(#[from] TransferError),
    /// The answer is not an index state.
    #[error("couldn't parse the poe.ninja league list: {0}")]
    Format(#[from] serde_json::Error),
    /// The answer has no public build league.
    #[error("poe.ninja returned no public leagues")]
    Empty,
}

/// The index state of poe.ninja for `game`, which lists its leagues.
#[must_use]
pub const fn index_state_url(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "https://poe.ninja/poe1/api/data/index-state",
        Game::Poe2 => "https://poe.ninja/poe2/api/data/index-state",
    }
}

#[derive(Deserialize)]
struct IndexState {
    #[serde(rename = "buildLeagues")]
    build_leagues: Vec<IndexLeague>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IndexLeague {
    url: String,
    display_name: String,
    is_private: bool,
}

/// The public build leagues of the index state `json`, in the order of poe.ninja. The first is
/// the current league.
///
/// # Errors
///
/// Returns an error if `json` is not an index state or has no public build league.
pub fn parse_build_leagues(json: &str) -> Result<Vec<BuildLeague>, BuildLeaguesError> {
    let state: IndexState = serde_json::from_str(json)?;
    let leagues: Vec<BuildLeague> = state
        .build_leagues
        .into_iter()
        .filter(|league| !league.is_private)
        .map(|league| BuildLeague {
            display_name: league.display_name,
            slug: league.url,
        })
        .collect();
    if leagues.is_empty() {
        return Err(BuildLeaguesError::Empty);
    }
    Ok(leagues)
}

/// Where the app gets the build leagues of poe.ninja.
pub trait BuildLeagueSource: Send + Sync {
    /// The public build leagues of `game`, the current league first.
    ///
    /// # Errors
    ///
    /// Returns an error if the list does not load.
    fn build_leagues(&self, game: Game) -> Result<Vec<BuildLeague>, BuildLeaguesError>;
}

/// Gets the league list from poe.ninja over HTTPS with the proxy of the system. The request has
/// the User-Agent of the app and nothing about the user or the computer.
#[derive(Debug, Clone, Copy, Default)]
pub struct PoeNinjaHttps;

impl BuildLeagueSource for PoeNinjaHttps {
    fn build_leagues(&self, game: Game) -> Result<Vec<BuildLeague>, BuildLeaguesError> {
        let answer = https_request(Request::Get(index_state_url(game)), TIME_LIMIT)?;
        if answer.status != 200 {
            return Err(TransferError::Status(answer.status).into());
        }
        parse_build_leagues(&read_text(answer.body)?)
    }
}
