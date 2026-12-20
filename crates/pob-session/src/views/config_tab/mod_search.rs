//! Mod Browser search order.

use pob_build::ModBrowserEntry;
use pob_format::search::SearchQuery;

/// Ranks the entries that contain the whole query text first, then the other entries that match
/// the search `query`, then the entries that a one-word query matches as a split prefix
/// (`maxlife`). Keeps the catalog order within a rank.
#[must_use]
pub fn filter(entries: &[ModBrowserEntry], query: &str) -> Vec<usize> {
    let search = SearchQuery::parse(query);
    let query = query.trim().to_lowercase();
    let one_word = query.split_whitespace().count() == 1;
    let mut matches = [Vec::new(), Vec::new(), Vec::new()];
    for (index, entry) in entries.iter().enumerate() {
        let text = entry.text.to_lowercase();
        if search.matches_text(&[&text]) {
            if !query.is_empty() && text.contains(&query) {
                matches[0].push(index);
            } else {
                matches[1].push(index);
            }
        } else if one_word && query.len() >= 3 && split_prefix(&text, &query) {
            matches[2].push(index);
        }
    }
    matches.into_iter().flatten().collect()
}

fn split_prefix(text: &str, query: &str) -> bool {
    let mut words = text
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty());
    let mut previous = words.next().unwrap_or_default();
    words.any(|word| {
        let matches = (2..query.len()).any(|at| {
            query
                .split_at_checked(at)
                .is_some_and(|(left, right)| previous.starts_with(left) && word.starts_with(right))
        });
        previous = word;
        matches
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(texts: &[&str]) -> Vec<ModBrowserEntry> {
        texts
            .iter()
            .map(|text| ModBrowserEntry {
                text: (*text).to_owned(),
                sources: Vec::new(),
            })
            .collect()
    }

    #[test]
    fn ranks_substring_then_all_words_then_split_prefix_matches() {
        let entries = entries(&[
            "Adds 10 to 20 Fire Damage to Attacks",
            "+50 to maximum Life",
            "20% increased Fire Damage",
            "Fire Attacks have Fire",
        ]);
        assert_eq!(filter(&entries, " fire damage "), [0, 2]);
        assert_eq!(filter(&entries, "fire attacks"), [3, 0]);
        assert_eq!(filter(&entries, "maxlife"), [1]);
        assert_eq!(filter(&entries, "chaos"), [0_usize; 0]);
        assert_eq!(filter(&entries, "(life|attacks) -have"), [0, 1]);
        assert_eq!(filter(&entries, ""), [0, 1, 2, 3]);
    }

    #[test]
    fn keeps_the_catalog_order_within_a_rank() {
        let entries = entries(&[
            "10% increased Attack Speed",
            "10% increased Critical Strike Chance",
            "20% increased Fire Damage",
            "+50 to maximum Life",
        ]);
        assert_eq!(filter(&entries, "maxlife"), [3]);
        assert_eq!(filter(&entries, "chance critical"), [1]);
        assert_eq!(filter(&entries, "increased"), [0, 1, 2]);
        assert_eq!(filter(&entries, "nonexistent"), [0_usize; 0]);
    }

    #[test]
    fn exclusions_are_not_bypassed_by_raw_substring_ranking() {
        let entries = entries(&[
            "-10% to Fire Resistance",
            "-15 to Total Mana Cost of Non-Channelling Skills",
            "+50 to maximum Life",
        ]);
        assert_eq!(filter(&entries, "-10"), [1, 2]);
        assert_eq!(filter(&entries, "-15"), [0, 2]);
        assert_eq!(filter(&entries, "-1"), [2]);
    }
}
