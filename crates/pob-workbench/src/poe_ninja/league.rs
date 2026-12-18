//! The poe.ninja league of a search: the league of a pasted builds URL, and the last league of
//! each game.

use pob_core::Game;

use crate::{Workbench, WorkbenchError};

const SCHEMES: [&str; 2] = ["https://", "http://"];

/// The league slug of a pasted poe.ninja builds URL: the path segment after `builds/`, as in
/// `https://poe.ninja/poe2/builds/vaal?class=Abyssal+Lich`. Other text is the league as typed.
#[must_use]
pub fn league_slug(input: &str) -> &str {
    builds_url_slug(input.trim_start()).unwrap_or(input)
}

fn builds_url_slug(url: &str) -> Option<&str> {
    let rest = SCHEMES
        .iter()
        .find_map(|scheme| strip_prefix_ignore_case(url, scheme))?;
    let rest = strip_prefix_ignore_case(rest, "www.").unwrap_or(rest);
    let rest = strip_prefix_ignore_case(rest, "poe.ninja/")?;
    let rest = strip_prefix_ignore_case(rest, "poe2/").unwrap_or(rest);
    let rest = strip_prefix_ignore_case(rest, "builds/")?;
    let end = rest
        .find(|c: char| matches!(c, '/' | '?' | '#') || c.is_whitespace())
        .unwrap_or(rest.len());
    let slug = &rest[..end];
    (!slug.is_empty()).then_some(slug)
}

fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &text[prefix.len()..])
}

impl Workbench {
    /// The last poe.ninja league of `game` that a search used. Empty when there is none.
    #[must_use]
    pub fn poe_ninja_league(&self, game: Game) -> String {
        self.settings.poe_ninja_league(game)
    }

    /// Remembers the trimmed `league` as the last poe.ninja league of `game`, also for the next
    /// launches.
    ///
    /// # Errors
    ///
    /// Returns an error if the settings file cannot be written.
    pub fn remember_poe_ninja_league(
        &self,
        game: Game,
        league: &str,
    ) -> Result<(), WorkbenchError> {
        self.settings
            .remember_poe_ninja_league(game, league.trim())
            .map_err(WorkbenchError::WriteSettings)
    }
}
