//! The search of the Calcs tab, which marks the labels that match (`CalcsTab:SearchMatch`).

use pob_build::CalcSubSectionView;
use pob_format::search::SearchQuery;

/// Whether a label shows as a search match: never inside a popped-out overlay or for an empty
/// search.
#[must_use]
pub fn label_matches_search(label: &str, search: &SearchQuery, in_overlay: bool) -> bool {
    !in_overlay && !search.is_empty() && search.matches_text(&[label])
}

/// Whether the heading matches directly or a collapsed sub-section hides a matching label.
#[must_use]
pub fn heading_matches_search(
    sections: &[CalcSubSectionView],
    index: usize,
    search: &SearchQuery,
    collapsed: bool,
    in_overlay: bool,
) -> bool {
    let Some(section) = sections.get(index) else {
        return false;
    };
    let matches = |label| label_matches_search(label, search, in_overlay);
    if matches(&section.label) {
        return true;
    }
    let hidden = if index == 0 {
        sections
    } else {
        &sections[index..=index]
    };
    collapsed
        && hidden.iter().any(|section| {
            matches(&section.label)
                || section
                    .rows
                    .iter()
                    .filter_map(|row| row.label.as_deref())
                    .any(matches)
        })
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

    #[test]
    fn a_collapsed_heading_matches_the_labels_it_hides() {
        use pob_build::{CalcRowView, CalcSubSectionView};

        let section = |label: &str, row: &str| CalcSubSectionView {
            id: label.to_owned(),
            label: label.to_owned(),
            extra: Vec::new(),
            collapsed: false,
            col_width: None,
            rows: vec![CalcRowView {
                label: Some(row.to_owned()),
                color: None,
                cells: Vec::new(),
            }],
        };
        let sections = [
            section("Damage", "DPS"),
            section("Ailments", "Shock effect"),
        ];
        let search = SearchQuery::parse("shock");
        assert!(super::heading_matches_search(
            &sections, 0, &search, true, false
        ));
        assert!(super::heading_matches_search(
            &sections, 1, &search, true, false
        ));
        assert!(!super::heading_matches_search(
            &sections, 0, &search, false, false
        ));
        assert!(!super::heading_matches_search(
            &sections, 0, &search, true, true
        ));
    }
}
