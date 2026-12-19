//! The rows of the Calcs comparison (`CompareTab:DrawCalcs`): the sections of the active build,
//! with the first cell of each row for both builds.

use std::collections::BTreeSet;

use pob_build::{CalcRowView, CalcSectionView, CalcSubSectionView, TextSpan};

/// A row with the value of each build. `None` where the build does not show the row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompareCalcRow {
    /// Label of the row.
    pub label: String,
    /// Id of the first cell, the same for both builds. `None` without a breakdown.
    pub cell_id: Option<String>,
    /// Upstream color name of the label.
    pub color: Option<String>,
    /// First value of the active build.
    pub primary: Option<Vec<TextSpan>>,
    /// First value of the compared build.
    pub compared: Option<Vec<TextSpan>>,
}

impl CompareCalcRow {
    /// Whether `other` is this row. Rows of other sections can have the same label.
    #[must_use]
    pub fn is(&self, other: &Self) -> bool {
        self.label == other.label && self.cell_id == other.cell_id
    }

    /// Whether the row shows the same value in both builds, with the same modifiers and breakdown
    /// (`calcRowMatchesBetweenBuilds`). `differing` has the cells whose breakdowns differ.
    fn matches(&self, differing: &BTreeSet<String>) -> bool {
        match (&self.primary, &self.compared) {
            (Some(own), Some(other)) => {
                plain(own) == plain(other)
                    && self
                        .cell_id
                        .as_ref()
                        .is_none_or(|id| !differing.contains(id))
            }
            _ => false,
        }
    }
}

/// A part of a section with the rows of both builds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompareCalcSubSection {
    /// Header.
    pub label: String,
    /// Summary of the active build.
    pub primary_extra: Vec<TextSpan>,
    /// Summary of the compared build.
    pub compared_extra: Vec<TextSpan>,
    /// Rows.
    pub rows: Vec<CompareCalcRow>,
}

/// A section of the active build with the rows of both builds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompareCalcSection {
    /// Upstream id of the section.
    pub id: String,
    /// Parts with rows.
    pub sub_sections: Vec<CompareCalcSubSection>,
}

fn plain(spans: &[TextSpan]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}

/// The first row of each label, by label, in order.
fn first_rows(rows: &[CalcRowView]) -> Vec<(&str, &CalcRowView)> {
    let mut seen = BTreeSet::new();
    rows.iter()
        .filter_map(|row| row.label.as_deref().map(|label| (label, row)))
        .filter(|(label, _)| seen.insert(*label))
        .collect()
}

fn first_text(row: Option<&CalcRowView>) -> Option<Vec<TextSpan>> {
    row.and_then(|row| row.cells.first())
        .map(|cell| cell.text.clone())
}

fn first_id(row: Option<&CalcRowView>) -> Option<String> {
    row.and_then(|row| row.cells.first())
        .and_then(|cell| cell.id.clone())
}

fn find<'a>(rows: &[(&str, &'a CalcRowView)], label: &str) -> Option<&'a CalcRowView> {
    rows.iter()
        .find(|(each, _)| *each == label)
        .map(|(_, row)| *row)
}

/// Rows of either build, in the order of the active build, then those of the compared build.
fn merged_rows(
    primary: &CalcSubSectionView,
    compared: Option<&CalcSubSectionView>,
) -> Vec<CompareCalcRow> {
    let own = first_rows(&primary.rows);
    let other = compared.map_or_default(|sub| first_rows(&sub.rows));
    let mut labels: Vec<&str> = own.iter().map(|(label, _)| *label).collect();
    labels.extend(
        other
            .iter()
            .map(|(label, _)| *label)
            .filter(|label| find(&own, label).is_none()),
    );
    labels
        .into_iter()
        .map(|label| {
            let (mine, theirs) = (find(&own, label), find(&other, label));
            CompareCalcRow {
                label: label.to_owned(),
                cell_id: first_id(mine).or_else(|| first_id(theirs)),
                color: mine
                    .and_then(|row| row.color.clone())
                    .or_else(|| theirs.and_then(|row| row.color.clone())),
                primary: first_text(mine),
                compared: first_text(theirs),
            }
        })
        .collect()
}

fn compare_sub_section(
    primary: &CalcSubSectionView,
    compared: Option<&CalcSubSectionView>,
    differing: Option<&BTreeSet<String>>,
) -> Option<CompareCalcSubSection> {
    let compared_extra = compared.map_or_default(|sub| sub.extra.clone());
    let rows: Vec<_> = merged_rows(primary, compared)
        .into_iter()
        .filter(|row| differing.is_none_or(|differing| !row.matches(differing)))
        .collect();
    let extra_differs = plain(&primary.extra) != plain(&compared_extra);
    if rows.is_empty() && !(differing.is_some() && extra_differs) {
        return None;
    }
    Some(CompareCalcSubSection {
        label: primary.label.clone(),
        primary_extra: primary.extra.clone(),
        compared_extra,
        rows,
    })
}

/// The sections of the active build with the rows of both builds. With `differing`, only the
/// differences show: rows that match in both builds are left out, as are parts and sections
/// without rows, unless the summaries of a part differ. `differing` has the cells whose modifiers
/// or breakdowns differ. `None` shows every row.
#[must_use]
pub fn compare_calc_sections(
    primary: &[CalcSectionView],
    compared: &[CalcSectionView],
    differing: Option<&BTreeSet<String>>,
) -> Vec<CompareCalcSection> {
    primary
        .iter()
        .filter_map(|section| {
            let other = compared
                .iter()
                .find(|each| each.id == section.id)
                .map_or(&[][..], |each| &each.sub_sections);
            let sub_sections: Vec<_> = section
                .sub_sections
                .iter()
                .filter_map(|sub| {
                    let matched = other.iter().find(|each| each.label == sub.label);
                    compare_sub_section(sub, matched, differing)
                })
                .collect();
            (!sub_sections.is_empty()).then(|| CompareCalcSection {
                id: section.id.clone(),
                sub_sections,
            })
        })
        .collect()
}

/// The pinned row after a click on `row`, or on no row for `None`: the clicked row, or none on a
/// click of the pinned row, of a row without a breakdown, or of no row (`calcsPinnedColData`).
#[must_use]
pub fn next_pinned(
    last: Option<&CompareCalcRow>,
    row: Option<&CompareCalcRow>,
) -> Option<CompareCalcRow> {
    let row = row.filter(|row| row.cell_id.is_some())?;
    if last.is_some_and(|last| last.is(row)) {
        return None;
    }
    Some(row.clone())
}
