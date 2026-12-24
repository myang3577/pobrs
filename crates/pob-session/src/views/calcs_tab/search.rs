//! The search of the Calcs tab, which shows the rows that match in every subject.

use pob_build::{CalcSectionView, CalcSubSectionView};
use pob_format::search::SearchQuery;

/// Whether a label is a match of the search. An empty search has no match.
#[must_use]
pub fn label_matches_search(label: &str, search: &SearchQuery) -> bool {
    !search.is_empty() && search.matches_text(&[label])
}

/// The indices of the rows of `sub` that `search` shows: every row for an empty search or a match
/// of the heading, else the rows with a match and the column headings above them.
#[must_use]
pub fn shown_rows(sub: &CalcSubSectionView, search: &SearchQuery) -> Vec<usize> {
    if search.is_empty() || label_matches_search(&sub.label, search) {
        return (0..sub.rows.len()).collect();
    }
    let mut shown = Vec::new();
    let mut headings = None;
    for (index, row) in sub.rows.iter().enumerate() {
        let Some(label) = &row.label else {
            headings = Some(index);
            continue;
        };
        if label_matches_search(label, search) {
            // A row with one value has no columns.
            if row.cells.len() > 1 {
                shown.extend(headings.take());
            }
            shown.push(index);
        }
    }
    shown
}

/// The number of labeled rows of `section` that a search shows.
#[must_use]
pub fn match_count(section: &CalcSectionView, search: &SearchQuery) -> usize {
    section
        .sub_sections
        .iter()
        .map(|sub| {
            shown_rows(sub, search)
                .into_iter()
                .filter(|&index| sub.rows[index].label.is_some())
                .count()
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use pob_build::{CalcCellView, CalcRowView, CalcSubSectionView};
    use pob_format::search::SearchQuery;

    use super::{label_matches_search, shown_rows};

    #[test]
    fn finds_labels_with_the_search_syntax() {
        let search =
            |query: &str, label: &str| label_matches_search(label, &SearchQuery::parse(query));
        assert!(search("endurance", "Endurance Charges"));
        assert!(search("(fire|cold) res", "Cold Resistance"));
        assert!(search("/^total/", "Total DPS"));
        assert!(!search("/^dps/", "Total DPS"));
        assert!(!search("", "Endurance"));
    }

    #[test]
    fn a_match_shows_its_row_and_the_column_headings() {
        let row = |label: Option<&str>, cells: usize| CalcRowView {
            label: label.map(str::to_owned),
            color: None,
            cells: vec![
                CalcCellView {
                    text: Vec::new(),
                    id: None
                };
                cells
            ],
        };
        let sub = CalcSubSectionView {
            id: "DamagingHits".to_owned(),
            label: "Damaging Hits".to_owned(),
            extra: Vec::new(),
            collapsed: false,
            col_width: Some(95),
            rows: vec![
                row(None, 6),
                row(Some("Hit taken"), 6),
                row(None, 6),
                row(Some("Guard"), 1),
                row(Some("Guard"), 6),
                row(Some("Aegis"), 6),
            ],
        };
        let shown = |query: &str| shown_rows(&sub, &SearchQuery::parse(query));
        assert_eq!(shown("guard"), [3, 2, 4]);
        assert_eq!(shown("taken"), [0, 1]);
        assert_eq!(shown("damaging"), [0, 1, 2, 3, 4, 5]);
        assert_eq!(shown("nothing"), [0; 0]);
        assert_eq!(shown("").len(), 6);
    }
}
