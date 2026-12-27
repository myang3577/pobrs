//! Links to the poe.ninja builds search: the search URL, the filters that match a build, and the
//! public build leagues of poe.ninja. Also the prices of items on poe.ninja.

mod builds_url;
mod filter_groups;
mod leagues;
mod names;
pub mod prices;
mod similar_filters;

pub use builds_url::{LinkedSupports, PoeNinjaSearch, PoeNinjaUrlError};
pub use filter_groups::FilterGroup;
pub use leagues::{
    BuildLeague, BuildLeagueSource, BuildLeaguesError, PoeNinjaHttps, index_state_url,
    parse_build_leagues,
};
pub use similar_filters::{SimilarBuildFilters, SkillFilter};

#[cfg(test)]
mod builds_url_tests;
#[cfg(test)]
mod filter_groups_tests;
#[cfg(test)]
mod keystone_and_unique_tests;
#[cfg(test)]
mod leagues_tests;
#[cfg(test)]
mod names_tests;
#[cfg(test)]
mod similar_filters_tests;
