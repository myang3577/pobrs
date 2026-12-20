//! Links to the poe.ninja builds search: the search URL, the filters that match a build, and the
//! league of the search.

mod builds_url;
mod filter_groups;
mod league;
mod names;
mod similar_filters;

pub use builds_url::{PoeNinjaSearch, PoeNinjaUrlError};
pub use filter_groups::FilterGroup;
pub use league::league_slug;
pub use similar_filters::SimilarBuildFilters;

#[cfg(test)]
mod builds_url_tests;
#[cfg(test)]
mod filter_groups_tests;
#[cfg(test)]
mod league_tests;
#[cfg(test)]
mod names_tests;
#[cfg(test)]
mod similar_filters_tests;
