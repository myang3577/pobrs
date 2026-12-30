//! The search of the entries.

use pob_format::search::SearchQuery;

use super::DatabaseEntry;

/// The kinds of `entries`, sorted by name.
#[must_use]
pub fn groups(entries: &[DatabaseEntry]) -> Vec<String> {
    let mut groups: Vec<String> = entries
        .iter()
        .map(|entry| entry.group.clone())
        .filter(|group| !group.is_empty())
        .collect();
    groups.sort();
    groups.dedup();
    groups
}

/// The positions of the entries of `entries` that match `search` and are of the kind `group`, in
/// their order. The entry that has the search as its name is first, then the entries whose name
/// matches.
#[must_use]
pub fn matching<'a>(
    entries: impl IntoIterator<Item = &'a DatabaseEntry>,
    search: &str,
    group: Option<&str>,
) -> Vec<usize> {
    let query = SearchQuery::parse(search);
    let name = search.trim();
    let (mut exact, mut names, mut others) = (Vec::new(), Vec::new(), Vec::new());
    for (index, entry) in entries.into_iter().enumerate() {
        if group.is_some_and(|group| entry.group != group) {
            continue;
        }
        if query.is_empty() {
            names.push(index);
            continue;
        }
        let lines: Vec<&str> = [&entry.name, &entry.detail, &entry.group]
            .into_iter()
            .chain(&entry.lines)
            .map(String::as_str)
            .collect();
        // A word that the search excludes can be in any line.
        if query.matches_text(&lines) {
            if entry.name.eq_ignore_ascii_case(name) {
                exact.push(index);
            } else if query.matches_text(&[&entry.name]) {
                names.push(index);
            } else {
                others.push(index);
            }
        }
    }
    exact.append(&mut names);
    exact.append(&mut others);
    exact
}
