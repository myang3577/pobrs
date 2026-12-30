//! The search of the entries.

use pob_format::search::SearchQuery;

use super::{DatabaseEntry, EntryFilter};

/// How well an entry matches a search, the best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchRank {
    /// The search is the name of the entry.
    Exact,
    /// The name matches.
    Name,
    /// Only the other text matches.
    Text,
    /// Only the text of a legacy modifier matches.
    Legacy,
}

/// The entries of a category that match a search.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Matches {
    /// The positions of the entries, the best first, then in their order.
    pub rows: Vec<usize>,
    /// The rank of the first one. `None` without a match.
    pub best: Option<MatchRank>,
}

/// The entries of `entries` that match `search` and pass `filter`.
#[must_use]
pub fn matching<'a>(
    entries: impl IntoIterator<Item = &'a DatabaseEntry>,
    search: &str,
    filter: Option<&EntryFilter>,
) -> Matches {
    let query = SearchQuery::parse(search);
    let name = search.trim();
    let rank = |entry: &DatabaseEntry| {
        if query.is_empty() {
            return Some(MatchRank::Name);
        }
        let lines: Vec<&str> = [entry.name.as_str(), &entry.detail]
            .into_iter()
            .chain(entry.kind())
            .chain(entry.lines.iter().map(String::as_str))
            .collect();
        // A word that the search excludes can be in any line.
        if query.matches_text(&lines) {
            return Some(if entry.name.eq_ignore_ascii_case(name) {
                MatchRank::Exact
            } else if query.matches_text(&[&entry.name]) {
                MatchRank::Name
            } else {
                MatchRank::Text
            });
        }
        if entry.legacy_lines.is_empty() {
            return None;
        }
        let legacy = entry.legacy_lines.iter().map(String::as_str);
        let lines: Vec<&str> = lines.into_iter().chain(legacy).collect();
        query.matches_text(&lines).then_some(MatchRank::Legacy)
    };
    let mut ranked: Vec<(MatchRank, usize)> = entries
        .into_iter()
        .enumerate()
        .filter(|(_, entry)| filter.is_none_or(|filter| entry.filters.contains(filter)))
        .filter_map(|(index, entry)| Some((rank(entry)?, index)))
        .collect();
    ranked.sort_unstable();
    Matches {
        best: ranked.first().map(|(rank, _)| *rank),
        rows: ranked.into_iter().map(|(_, index)| index).collect(),
    }
}
