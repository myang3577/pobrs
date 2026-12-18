//! Links to the poe.ninja builds search: the search URL and the filters that match a build.

mod builds_url;
mod names;
mod similar_filters;

pub use builds_url::{PoeNinjaSearch, PoeNinjaUrlError};
pub use similar_filters::SimilarBuildFilters;

#[cfg(test)]
mod builds_url_tests;
#[cfg(test)]
mod names_tests;
#[cfg(test)]
mod similar_filters_tests;
