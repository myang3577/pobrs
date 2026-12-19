//! Filtering and ordering of the configuration catalog.

use std::collections::HashSet;

use pob_build::{ConfigHeadingView, ConfigSectionView};

use super::{OptionRow, option_rows};
use crate::BuildView;

/// The section that contains the custom modifier groups.
pub const CUSTOM_MODIFIERS: &str = "Custom Modifiers";

/// One visible option and its eligibility in the active build.
pub struct VisibleOption<'a> {
    /// The option with its saved and displayed values.
    pub row: OptionRow<'a>,
    /// The build has a changed value but cannot use this option.
    pub invalid: bool,
}

/// One visible row in a configuration section.
pub enum CatalogRow<'a> {
    /// A label above related options.
    Heading(&'a ConfigHeadingView),
    /// A control with its label and value.
    Option(VisibleOption<'a>),
}

/// One section of the filtered catalog.
pub struct CatalogSection<'a> {
    /// Display label.
    pub name: &'a str,
    /// Preferred column, numbered from one.
    pub column: Option<u8>,
    /// Visible rows in display order.
    pub rows: Vec<CatalogRow<'a>>,
}

struct Filter<'a> {
    used: HashSet<&'a str>,
    needles: Vec<String>,
    show_all: bool,
}

impl Filter<'_> {
    fn eligible(&self, id: &str, excluded: bool) -> bool {
        self.used.contains(id) || (self.show_all && !excluded)
    }

    fn matches(&self, label: &str) -> bool {
        let label = label.to_lowercase();
        self.needles.is_empty() || self.needles.iter().any(|needle| label.contains(needle))
    }

    fn rows<'a>(&self, section: &'a ConfigSectionView, build: &BuildView) -> Vec<CatalogRow<'a>> {
        let mut headings = section
            .headings
            .iter()
            .filter(|h| self.eligible(&h.id, h.show_all_excluded) && self.matches(&h.label))
            .peekable();
        let mut rows = Vec::new();
        for (index, row) in option_rows(section, build).into_iter().enumerate() {
            while headings
                .peek()
                .is_some_and(|heading| heading.before <= index)
            {
                rows.extend(headings.next().map(CatalogRow::Heading));
            }
            let option = row.option;
            let invalid = !self.eligible(&option.id, option.show_all_excluded);
            if (invalid && (option.hide_if_invalid || !row.value.changed))
                || !self.matches(&option.label)
            {
                continue;
            }
            rows.push(CatalogRow::Option(VisibleOption { row, invalid }));
        }
        rows.extend(headings.map(CatalogRow::Heading));
        rows
    }
}

/// Filters options and section headings by eligibility and label. Sections without rows are left
/// out. Custom Modifiers stays visible at its catalog position regardless of the search, or last in
/// the first column when the catalog has no such section.
#[must_use]
pub fn visible_sections<'a>(
    sections: &'a [ConfigSectionView],
    build: &BuildView,
    query: &str,
    show_all: bool,
) -> Vec<CatalogSection<'a>> {
    let query = query.trim().to_lowercase();
    let filter = Filter {
        used: build
            .visible_config_options
            .iter()
            .map(String::as_str)
            .collect(),
        needles: query
            .split('|')
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect(),
        show_all,
    };
    let mut visible: Vec<_> = sections
        .iter()
        .filter_map(|section| {
            let custom = section.name == CUSTOM_MODIFIERS;
            let rows = if custom {
                Vec::new()
            } else {
                filter.rows(section, build)
            };
            (custom || !rows.is_empty()).then_some(CatalogSection {
                name: &section.name,
                column: section.column,
                rows,
            })
        })
        .collect();
    if !visible
        .iter()
        .any(|section| section.name == CUSTOM_MODIFIERS)
    {
        visible.push(CatalogSection {
            name: CUSTOM_MODIFIERS,
            column: Some(1),
            rows: Vec::new(),
        });
    }
    visible
}
