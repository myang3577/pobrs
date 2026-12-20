//! The search of the Calcs tab, which marks the labels that match (`CalcsTab:SearchMatch`).

use pob_format::search::SearchQuery;

/// Whether a label shows as a search match: never inside a popped-out overlay or for an empty
/// search.
#[must_use]
pub fn label_matches_search(label: &str, search: &SearchQuery, in_overlay: bool) -> bool {
    !in_overlay && !search.is_empty() && search.matches_text(&[label])
}

#[cfg(test)]
mod tests {
    use pob_format::search::SearchQuery;

    use super::label_matches_search;

    #[test]
    fn marks_labels_that_match_outside_overlays() {
        let search = |query: &str, label: &str| {
            label_matches_search(label, &SearchQuery::parse(query), false)
        };
        assert!(search("endurance", "Endurance Charges"));
        assert!(search("(fire|cold) res", "Cold Resistance"));
        assert!(search("/^total/", "Total DPS"));
        assert!(!search("/^dps/", "Total DPS"));
        assert!(!search("", "Endurance"));
        let query = SearchQuery::parse("endurance");
        assert!(!label_matches_search("Endurance", &query, true));
    }
}
