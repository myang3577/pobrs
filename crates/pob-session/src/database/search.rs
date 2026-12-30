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
/// their order. The entries whose name matches are first.
#[must_use]
pub fn matching<'a>(
    entries: impl IntoIterator<Item = &'a DatabaseEntry>,
    search: &str,
    group: Option<&str>,
) -> Vec<usize> {
    let query = SearchQuery::parse(search);
    let (mut names, mut others) = (Vec::new(), Vec::new());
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
            if query.matches_text(&[&entry.name]) {
                names.push(index);
            } else {
                others.push(index);
            }
        }
    }
    names.append(&mut others);
    names
}
